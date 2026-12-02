use crate::cli::{confirm, interactive};
use crate::git::{Location, changes, head, location};
use crate::manifest::{
    MANIFESTS_DIR, Manifest, Repository, definition, select, selection, valid_name,
};
use crate::{Error, Result};
use std::fs;
use std::path::Path;

pub fn list(root: &Path) -> Result<()> {
    let active = selection(root)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join(MANIFESTS_DIR))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "yaml") && path.is_file() {
            if let Some(name) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|n| valid_name(n))
            {
                match Manifest::load(root, name) {
                    Ok(_) => names.push(name.to_owned()),
                    Err(e) => eprintln!("warning: skipping {name}: {e}"),
                }
            }
        }
    }
    names.sort();
    for name in names {
        let mark = if Some(&name) == active.as_ref() {
            "*"
        } else {
            " "
        };
        println!("{mark} {name}");
    }
    Ok(())
}

pub fn checkout(root: &Path, name: &str) -> Result<()> {
    selection(root)?;
    Manifest::load(root, name)?;
    select(root, name, false)?;
    println!("selected {name}");
    Ok(())
}

pub fn export(root: &Path, name: &str, mut manifest: Manifest, pin: Option<bool>) -> Result<()> {
    let dest = definition(root, name)?;
    if dest.try_exists()? {
        return Err(Error::Usage(format!("manifest {name} already exists")));
    }
    let pin = match pin {
        Some(choice) => choice,
        None if interactive() => confirm("Pin all repositories to their current commits?")?,
        None => {
            return Err(Error::Usage(
                "manifest export requires --pin or --copy outside an interactive terminal".into(),
            ));
        }
    };
    if pin && manifest.repos.is_empty() {
        return Err(Error::Usage("no repositories to pin".into()));
    }
    let base = manifest.base(root);
    let mut problems = Vec::new();
    for repo in &mut manifest.repos {
        if let Err(e) = prepare_export(root, &base, repo, pin) {
            problems.push(format!("{}: {e}", repo.destination));
        }
    }
    if !problems.is_empty() {
        return Err(Error::Operation(problems.join("\n")));
    }
    manifest.save(root, name, true)?;
    println!("saved manifest {name}");
    Ok(())
}

fn prepare_export(root: &Path, base: &Path, repo: &mut Repository, pin: bool) -> Result<()> {
    let path = base.join(&repo.destination);
    match location(root, base, repo)? {
        Location::Matching => {}
        Location::Different if !pin => {}
        Location::Missing | Location::Occupied if !pin => return Ok(()),
        _ => return Err(Error::Operation("missing or mismatched worktree".into())),
    }
    let dirty = changes(&path)?;
    if !dirty.is_empty() {
        return Err(Error::Operation(format!("uncommitted changes:\n{dirty}")));
    }
    if pin {
        repo.revision.commit = head(&path)?;
    }
    Ok(())
}
