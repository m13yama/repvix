use crate::manifest::Repository;
use crate::{Error, Result};
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn output(dir: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env("LC_ALL", "C")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| Error::io(format!("git in {}", dir.display()), e))
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let result = output(dir, args)?;
    if !result.status.success() {
        return Err(Error::Operation(format!(
            "git {} in {}: {}",
            args[0],
            dir.display(),
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(String::from_utf8(result.stdout)
        .map_err(|_| Error::Operation("invalid UTF-8 in Git output".into()))?
        .trim_end_matches('\n')
        .to_owned())
}

pub fn path_str(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error::Usage(format!("path is not UTF-8: {}", path.display())))
}

pub fn source(dir: &Path, url: &str) -> String {
    if url.contains(':') && !url.starts_with('/') && !url.starts_with('.') {
        return url.to_owned();
    }
    let path = dir.join(url);
    path.canonicalize()
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

pub fn origin_matches(root: &Path, path: &Path, repo: &Repository) -> bool {
    git(path, &["config", "--get", "remote.origin.url"])
        .is_ok_and(|url| source(path, &url) == source(root, &repo.url))
}

pub fn default_branch(dir: &Path, url: &str) -> Result<String> {
    git(dir, &["ls-remote", "--symref", "--", url, "HEAD"])
        .map_err(|e| {
            Error::Usage(format!(
                "cannot determine default branch; specify --branch: {e}"
            ))
        })?
        .lines()
        .find_map(|s| s.strip_prefix("ref: refs/heads/")?.strip_suffix("\tHEAD"))
        .map(str::to_owned)
        .ok_or_else(|| {
            Error::Usage(format!(
                "cannot determine default branch for {url}; specify --branch"
            ))
        })
}

pub fn is_tree(path: &Path) -> bool {
    path.join(".git").exists()
        && git(path, &["rev-parse", "--show-toplevel"])
            .is_ok_and(|root| path.canonicalize().is_ok_and(|p| p == Path::new(&root)))
}

pub fn changes(path: &Path) -> Result<String> {
    git(
        path,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )
}

pub fn discover(base: &Path) -> Result<Vec<PathBuf>> {
    discover_except(base, &HashSet::new())
}

fn discover_except(base: &Path, excluded: &HashSet<PathBuf>) -> Result<Vec<PathBuf>> {
    let mut repos = Vec::new();
    if base.try_exists()? {
        scan(base, excluded, &mut repos)?;
    }
    repos.sort();
    Ok(repos)
}

fn scan(dir: &Path, excluded: &HashSet<PathBuf>, repos: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir()
            || (entry.file_name() == ".git" || entry.file_name() == ".repvix")
        {
            continue;
        }
        let path = entry.path();
        if excluded.contains(&path) {
            continue;
        }
        if is_tree(&path) {
            repos.push(path.clone());
        }
        scan(&path, excluded, repos)?;
    }
    Ok(())
}

#[derive(Debug)]
pub enum Location {
    Missing,
    Matching,
    Different,
    Occupied,
}

pub fn location(root: &Path, base: &Path, repo: &Repository) -> Result<Location> {
    let mut path = base.to_owned();
    for component in repo.destination.split('/') {
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.is_dir() => return Ok(Location::Occupied),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Location::Missing),
            Err(e) => return Err(e.into()),
            _ => {}
        }
    }
    Ok(if !is_tree(&path) {
        Location::Occupied
    } else if origin_matches(root, &path, repo) {
        Location::Matching
    } else {
        Location::Different
    })
}

pub fn extras(
    root: &Path,
    manifest: &crate::manifest::Manifest,
    group: Option<&str>,
) -> Result<Vec<String>> {
    let base = manifest.base(root);
    let known: HashSet<_> = manifest
        .repos
        .iter()
        .map(|r| base.join(&r.destination))
        .collect();
    let excluded = manifest
        .repos
        .iter()
        .filter(|r| group.is_some_and(|g| g != r.group))
        .map(|r| base.join(&r.destination))
        .collect();
    discover_except(&base, &excluded)?
        .into_iter()
        .filter(|p| !known.contains(p))
        .map(|p| Ok(path_str(p.strip_prefix(&base).expect("discovered inside base"))?.to_owned()))
        .collect()
}

pub fn head(dir: &Path) -> Result<String> {
    git(dir, &["rev-parse", "--verify", "HEAD^{commit}"])
}
pub fn branch(dir: &Path) -> Result<String> {
    git(dir, &["branch", "--show-current"])
}
