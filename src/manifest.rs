use crate::{Error, Result};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use std::collections::HashSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub(crate) const MANIFESTS_DIR: &str = ".repvix/manifests";
const STATE_FILE: &str = ".repvix/state.yaml";
const MANIFEST_VERSION: u32 = 2;

pub fn repo_name(url: &str) -> Result<String> {
    let trimmed = url.trim().trim_end_matches('/');
    let basename = trimmed.rsplit(['/', ':']).next().unwrap_or("");
    let segment = basename.strip_suffix(".git").unwrap_or(basename);

    if segment.is_empty() || segment == "." || segment == ".." {
        return Err(Error::Config(format!(
            "cannot determine repository name from URL: {url}"
        )));
    }
    if segment.contains(['/', '\\']) {
        return Err(Error::Config(format!(
            "invalid repository name derived from URL: {segment}"
        )));
    }
    Ok(segment.to_owned())
}

fn validate_branch(branch: &str) -> Result<()> {
    if branch.is_empty()
        || branch == "HEAD"
        || branch.starts_with('-')
        || branch.starts_with("refs/")
        || branch.ends_with('.')
        || branch.contains("..")
        || branch.contains("@{")
        || branch.bytes().any(|byte| {
            byte <= b' '
                || byte == 0x7f
                || matches!(byte, b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')
        })
        || branch
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.') || part.ends_with(".lock"))
    {
        return Err(Error::Config(format!(
            "invalid repository branch: {branch:?}"
        )));
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub strict: bool,
    pub workspace: Workspace,
    #[serde(deserialize_with = "repository_list")]
    pub repos: Vec<Repository>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub name: String,
    pub base_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    pub group: String,
    pub destination: String,
    pub url: String,
    pub revision: Revision,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub branch: String,
    pub commit: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u32,
    #[serde(deserialize_with = "required_selection")]
    active_manifest: Option<String>,
}

// serde_yaml otherwise accepts a null sequence as an empty list.
fn repository_list<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<Repository>, D::Error> {
    Option::<Vec<Repository>>::deserialize(d)?
        .ok_or_else(|| serde::de::Error::custom("repos must be a list"))
}

// A missing key and an explicit YAML null have different meanings.
fn required_selection<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<String>, D::Error> {
    Option::deserialize(d)
}

pub fn valid_name(name: &str) -> bool {
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    (1..=64).contains(&name.len())
        && alnum(name.as_bytes()[0])
        && name.bytes().all(|b| alnum(b) || matches!(b, b'-' | b'_'))
}

pub fn definition(root: &Path, name: &str) -> Result<PathBuf> {
    if !valid_name(name) {
        return Err(Error::Usage(format!("invalid manifest name: {name:?}")));
    }
    Ok(root.join(MANIFESTS_DIR).join(format!("{name}.yaml")))
}

fn read_yaml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let file = fs::File::open(path).map_err(|e| Error::io(path.display().to_string(), e))?;
    // Decode YAML scalar types before deserializing strings (no implicit coercion).
    serde_yaml::from_reader::<_, serde_yaml::Value>(file)
        .and_then(serde_yaml::from_value)
        .map_err(|e| Error::Config(format!("{}: {e}", path.display())))
}

fn yaml<T: Serialize>(value: &T) -> Result<String> {
    serde_yaml::to_string(value).map_err(|e| Error::Config(e.to_string()))
}

fn write_file(path: &Path, contents: &str, create: bool) -> Result<()> {
    let write = || -> std::io::Result<()> {
        let parent = path.parent().expect("workspace file has parent");
        fs::create_dir_all(parent)?;
        let mut tmp = NamedTempFile::new_in(parent)?;
        if !create {
            if let Ok(metadata) = fs::metadata(path) {
                tmp.as_file().set_permissions(metadata.permissions())?;
            }
        }
        tmp.write_all(contents.as_bytes())?;
        tmp.as_file().sync_all()?;
        if create {
            tmp.persist_noclobber(path)?;
        } else {
            tmp.persist(path)?;
        }
        Ok(())
    };
    write().map_err(|e| Error::io(path.display().to_string(), e))
}

pub fn selection(root: &Path) -> Result<Option<String>> {
    let state: State = match read_yaml(&root.join(STATE_FILE)) {
        Err(Error::Io { source, .. }) if source.kind() == ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    if state.version != 1
        || state
            .active_manifest
            .as_deref()
            .is_some_and(|n| !valid_name(n))
    {
        return Err(Error::Config(
            "invalid selection in .repvix/state.yaml".into(),
        ));
    }
    Ok(state.active_manifest)
}

pub fn select(root: &Path, name: &str, create: bool) -> Result<()> {
    let state = State {
        version: 1,
        active_manifest: Some(name.into()),
    };
    write_file(&root.join(STATE_FILE), &yaml(&state)?, create)
}

impl Repository {
    pub fn validate(&self) -> Result<()> {
        if !valid_name(&self.group) {
            return Err(Error::Config(format!(
                "invalid group name: {:?}",
                self.group
            )));
        }
        if self.url.trim().is_empty()
            || self.url.contains(char::is_control)
            || self.destination.contains(['\\', '\0'])
            || self
                .destination
                .split('/')
                .any(|p| matches!(p, "" | "." | "..") || p.eq_ignore_ascii_case(".git"))
            || self.destination.rsplit('/').next() != Some(repo_name(&self.url)?.as_str())
        {
            return Err(Error::Config(format!(
                "invalid repository destination or URL: {} ({})",
                self.destination, self.url
            )));
        }
        validate_branch(&self.revision.branch)?;
        let id = &self.revision.commit;
        if id != "HEAD"
            && !(matches!(id.len(), 40 | 64)
                && id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        {
            return Err(Error::Config(format!("invalid commit: {id:?}")));
        }
        Ok(())
    }
}

impl Manifest {
    pub fn load(root: &Path, name: &str) -> Result<Self> {
        let manifest: Self = read_yaml(&definition(root, name)?)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<()> {
        if self.version != MANIFEST_VERSION
            || self.workspace.name.trim().is_empty()
            || self.workspace.base_path.trim().is_empty()
        {
            return Err(Error::Config(
                "invalid manifest version or workspace".into(),
            ));
        }
        let mut destinations = HashSet::new();
        for repo in &self.repos {
            repo.validate()?;
            if !destinations.insert(&repo.destination) {
                return Err(Error::Config(format!(
                    "duplicate destination: {}",
                    repo.destination
                )));
            }
        }
        Ok(())
    }

    pub fn base(&self, root: &Path) -> PathBuf {
        root.join(&self.workspace.base_path)
    }

    pub fn save(&self, root: &Path, name: &str, create: bool) -> Result<()> {
        self.validate()?;
        let encoded = yaml(self)?;
        // All fixed IDs are quoted, including hexadecimal IDs that look like numbers.
        let mut contents = String::new();
        let mut in_revision = false;
        for line in encoded.lines() {
            if line == "  revision:" {
                in_revision = true;
            }
            if let Some(value) = line.strip_prefix("    commit: ").filter(|_| in_revision) {
                in_revision = false;
                let id = value.trim_matches(['\'', '"']);
                if id != "HEAD" {
                    contents.push_str(&format!("    commit: \"{id}\"\n"));
                    continue;
                }
            }
            contents.push_str(line);
            contents.push('\n');
        }
        write_file(&definition(root, name)?, &contents, create)
    }
}

pub fn find_workspace(start: &Path) -> Result<&Path> {
    start
        .ancestors()
        .find(|p| p.join(MANIFESTS_DIR).is_dir())
        .ok_or_else(|| Error::Usage("not in a repvix workspace".into()))
}

fn ignore_local_files(root: &Path, base: &Path) -> Result<()> {
    let path = root.join(".gitignore");
    let original = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(Error::io(path.display().to_string(), e)),
    };
    let mut entries = vec![format!("/{STATE_FILE}")];
    if let Ok(relative) = base.canonicalize()?.strip_prefix(root) {
        if !relative.as_os_str().is_empty() && !Path::new(MANIFESTS_DIR).starts_with(relative) {
            let pattern = relative.to_string_lossy();
            if !pattern.contains(['\n', '\r']) {
                let mut escaped = String::new();
                for character in pattern.chars() {
                    if matches!(character, '*' | '?' | '[' | ']' | '\\') {
                        escaped.push('\\');
                    }
                    escaped.push(character);
                }
                entries.push(format!("/{escaped}/"));
            }
        }
    }
    let mut updated = original.clone();
    for entry in entries {
        if !original.lines().any(|line| line == entry) {
            if !updated.is_empty() && !updated.ends_with('\n') {
                updated.push('\n');
            }
            updated.push_str(&entry);
            updated.push('\n');
        }
    }
    if updated != original {
        write_file(&path, &updated, false)?;
    }
    Ok(())
}

pub fn init(root: &Path, name: Option<String>, base_path: String) -> Result<()> {
    let dir = root.join(MANIFESTS_DIR);
    if root.join(STATE_FILE).symlink_metadata().is_ok()
        || (dir.is_dir()
            && fs::read_dir(&dir)?
                .collect::<std::io::Result<Vec<_>>>()?
                .iter()
                .any(|p| p.path().extension().is_some_and(|e| e == "yaml")))
    {
        return Err(Error::Usage("workspace already initialized".into()));
    }
    let name = name.unwrap_or_else(|| {
        root.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("workspace")
            .into()
    });
    let manifest = Manifest {
        version: MANIFEST_VERSION,
        strict: false,
        workspace: Workspace { name, base_path },
        repos: vec![],
    };
    manifest.validate()?;
    fs::create_dir_all(manifest.base(root))?;
    manifest.save(root, "default", true)?;
    if let Err(error) = select(root, "default", true) {
        fs::remove_file(definition(root, "default")?)?;
        return Err(error);
    }
    if let Err(error) = ignore_local_files(root, &manifest.base(root)) {
        fs::remove_file(root.join(STATE_FILE))?;
        fs::remove_file(definition(root, "default")?)?;
        return Err(error);
    }
    println!("initialized manifest default");
    Ok(())
}
