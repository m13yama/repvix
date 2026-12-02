use crate::git::{branch, default_branch, discover, git, is_tree, path_str, source};
use crate::manifest::{Manifest, Repository, Revision, repo_name};
use crate::{Error, Result};
use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn add(
    root: &Path,
    name: &str,
    manifest: &mut Manifest,
    group: String,
    url: String,
    parent: Option<String>,
    branch: Option<String>,
) -> Result<()> {
    repo_name(&url)?;
    let url = source(&std::env::current_dir()?, &url);
    let basename = repo_name(&url)?;
    let destination = match parent.as_deref() {
        None | Some(".") => basename,
        Some(parent) => format!("{parent}/{basename}"),
    };
    if manifest
        .repos
        .iter()
        .any(|r| source(root, &r.url) == url || r.destination == destination)
    {
        return Err(Error::Usage(format!(
            "already registered: {destination} or {url}"
        )));
    }
    let branch = match branch {
        Some(b) => b,
        None => default_branch(root, &url)?,
    };
    let repo = Repository {
        group,
        destination,
        url,
        revision: Revision {
            branch,
            commit: "HEAD".into(),
        },
    };
    repo.validate()?;
    manifest.repos.push(repo);
    manifest.save(root, name, false)?;
    println!("added {}", manifest.repos.last().unwrap().destination);
    Ok(())
}

fn pattern(regex: &str) -> Result<Regex> {
    Regex::new(regex).map_err(|e| Error::Usage(format!("invalid regular expression: {e}")))
}

fn import_one(
    group: &str,
    base: &Path,
    path: &Path,
    url: Option<&str>,
    override_branch: Option<&str>,
    repos: &mut Vec<Repository>,
) -> Result<&'static str> {
    let path = path.canonicalize()?;
    let relative = path
        .strip_prefix(base)
        .map_err(|_| Error::Usage(format!("outside base path: {}", path.display())))?;
    if !is_tree(&path) {
        return Err(Error::Usage("not a Git worktree root".into()));
    }
    let url = match url {
        Some(u) => {
            repo_name(u)?;
            source(&std::env::current_dir()?, u)
        }
        None => source(
            &path,
            &git(&path, &["config", "--get", "remote.origin.url"])?,
        ),
    };
    let branch = match override_branch {
        Some(b) => b.to_owned(),
        None => {
            let b = branch(&path)?;
            if b.is_empty() {
                return Err(Error::Usage("detached HEAD; specify --branch".into()));
            }
            b
        }
    };
    let destination = path_str(relative)?.to_owned();
    let existing = repos.iter_mut().find(|r| r.destination == destination);
    let commit = existing
        .as_ref()
        .map_or("HEAD", |r| &r.revision.commit)
        .to_owned();
    let repo = Repository {
        group: group.to_owned(),
        destination,
        url,
        revision: Revision { branch, commit },
    };
    repo.validate()?;
    if let Some(old) = existing {
        *old = repo;
        Ok("updated")
    } else {
        repos.push(repo);
        Ok("imported")
    }
}

pub struct ImportOptions {
    pub paths: Vec<PathBuf>,
    pub regex: Option<String>,
    pub url: Option<String>,
    pub branch: Option<String>,
}

pub fn import(
    root: &Path,
    name: &str,
    manifest: &mut Manifest,
    group: &str,
    options: ImportOptions,
) -> Result<()> {
    let ImportOptions {
        mut paths,
        regex,
        url,
        branch,
    } = options;
    if url.is_some() && paths.len() != 1 {
        return Err(Error::Usage("--url requires exactly one path".into()));
    }
    let base = manifest.base(root).canonicalize()?;
    if let Some(regex) = regex {
        let regex = pattern(&regex)?;
        paths = discover(&base)?
            .into_iter()
            .filter(|p| {
                p.strip_prefix(&base)
                    .ok()
                    .and_then(Path::to_str)
                    .is_some_and(|s| regex.is_match(s))
            })
            .collect();
    }
    if paths.is_empty() {
        return Err(Error::Usage("no repositories matched".into()));
    }
    let mut success = 0;
    for path in &paths {
        match import_one(
            group,
            &base,
            path,
            url.as_deref(),
            branch.as_deref(),
            &mut manifest.repos,
        ) {
            Ok(action) => {
                println!("{action} {}", path.display());
                success += 1;
            }
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
    if success > 0 {
        manifest.save(root, name, false)?;
    }
    if success != paths.len() {
        return Err(Error::Operation(format!(
            "import failed for {} repositories",
            paths.len() - success
        )));
    }
    Ok(())
}

pub fn remove(
    root: &Path,
    name: &str,
    manifest: &mut Manifest,
    names: Vec<String>,
    regex: Option<String>,
) -> Result<()> {
    let mut selected = BTreeSet::new();
    if let Some(regex) = regex {
        let regex = pattern(&regex)?;
        selected.extend(
            manifest
                .repos
                .iter()
                .filter(|r| regex.is_match(&r.destination))
                .map(|r| r.destination.clone()),
        );
    } else {
        for requested in names {
            let base = manifest.base(root);
            let exact = manifest.repos.iter().find(|r| {
                r.destination == requested || base.join(&r.destination) == root.join(&requested)
            });
            let repo = if let Some(repo) = exact {
                repo
            } else {
                let mut matches = manifest
                    .repos
                    .iter()
                    .filter(|r| r.destination.rsplit('/').next() == Some(&requested));
                let repo = matches
                    .next()
                    .ok_or_else(|| Error::Usage(format!("unknown repository: {requested}")))?;
                if matches.next().is_some() {
                    return Err(Error::Usage(format!(
                        "ambiguous name: {requested}; specify destination"
                    )));
                }
                repo
            };
            selected.insert(repo.destination.clone());
        }
    }
    if selected.is_empty() {
        return Err(Error::Usage("no repositories matched for removal".into()));
    }
    manifest
        .repos
        .retain(|r| !selected.contains(&r.destination));
    manifest.save(root, name, false)?;
    for dest in selected {
        println!("removed {dest}");
    }
    Ok(())
}
