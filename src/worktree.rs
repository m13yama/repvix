use crate::git::{Location, branch, extras, git, head, location, path_str, source};
use crate::manifest::{Manifest, Repository};
use crate::{Error, Result};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Clone { recover: bool },
    Sync,
}

struct Checkout {
    target: String,
    branch: Option<String>,
    local_tip: Option<String>,
}

fn resolve(path: &Path, reference: &str) -> Result<String> {
    git(
        path,
        &["rev-parse", "--verify", &format!("{reference}^{{commit}}")],
    )
    .map_err(|error| Error::Operation(format!("cannot resolve {reference}: {error}")))
}

impl Checkout {
    fn prepare(path: &Path, repo: &Repository, fetch: bool) -> Result<Self> {
        let spec = &repo.revision;
        let (target, wanted, local_tip) = if spec.commit == "HEAD" {
            let remote = format!("refs/remotes/origin/{}", spec.branch);
            if fetch {
                let refspec = format!("+refs/heads/{}:{remote}", spec.branch);
                git(path, &["fetch", "--no-tags", "origin", &refspec])?;
            }
            let target = resolve(path, &remote)?;
            let local = resolve(path, &format!("refs/heads/{}", spec.branch)).ok();
            if let Some(id) = &local {
                if id != &target
                    && (!fetch || git(path, &["merge-base", "--is-ancestor", id, &target]).is_err())
                {
                    return Err(Error::Operation(format!(
                        "local branch {} differs from {remote}",
                        spec.branch
                    )));
                }
            }
            (target, Some(spec.branch.clone()), local)
        } else {
            if fetch && resolve(path, &spec.commit).is_err() {
                git(path, &["fetch", "--no-tags", "origin", &spec.commit])?;
            }
            if resolve(path, &spec.commit)? != spec.commit {
                return Err(Error::Operation(format!("not a commit: {}", spec.commit)));
            }
            (spec.commit.clone(), None, None)
        };
        let plan = Self {
            target,
            branch: wanted,
            local_tip,
        };
        if !plan.matches(path)? {
            let git_dir = PathBuf::from(git(path, &["rev-parse", "--absolute-git-dir"])?);
            for marker in [
                "MERGE_HEAD",
                "CHERRY_PICK_HEAD",
                "REVERT_HEAD",
                "rebase-apply",
                "rebase-merge",
                "sequencer",
                "BISECT_LOG",
            ] {
                if git_dir.join(marker).try_exists()? {
                    return Err(Error::Operation(format!(
                        "unfinished Git operation in {}",
                        path.display()
                    )));
                }
            }
            let current = head(path)?;
            // A file restored byte-for-byte can still have a stale index timestamp.
            git(path, &["update-index", "-q", "--refresh"])?;
            git(
                path,
                &["read-tree", "--dry-run", "-u", "-m", &current, &plan.target],
            )?;
            if let Some(wanted) = &plan.branch {
                if branch(path)? != *wanted
                    && git(path, &["worktree", "list", "--porcelain"])?
                        .lines()
                        .any(|s| s.strip_prefix("branch refs/heads/") == Some(wanted))
                {
                    return Err(Error::Operation(format!(
                        "branch {wanted} is checked out in another worktree"
                    )));
                }
            }
        }
        Ok(plan)
    }

    fn matches(&self, path: &Path) -> Result<bool> {
        Ok(head(path)? == self.target && branch(path)? == self.branch.as_deref().unwrap_or(""))
    }

    fn apply(&self, path: &Path) -> Result<()> {
        if self.matches(path)? {
            return Ok(());
        }
        if let Some(name) = &self.branch {
            let local = resolve(path, &format!("refs/heads/{name}")).ok();
            if local != self.local_tip {
                return Err(Error::Operation(format!(
                    "branch {name} changed during preparation"
                )));
            }
            match local {
                None => git(
                    path,
                    &[
                        "switch",
                        "--no-overwrite-ignore",
                        "-c",
                        name,
                        "--track",
                        &format!("refs/remotes/origin/{name}"),
                    ],
                )?,
                Some(id) if id == self.target => {
                    git(path, &["switch", "--no-overwrite-ignore", "--", name])?
                }
                Some(_) if branch(path)? == *name => git(
                    path,
                    &[
                        "merge",
                        "--ff-only",
                        "--no-autostash",
                        "--no-overwrite-ignore",
                        &self.target,
                    ],
                )?,
                // The target is a verified fast-forward. Switch and advance the inactive
                // branch in one checkout so a rejected switch leaves the branch intact.
                Some(_) => git(
                    path,
                    &["switch", "--no-overwrite-ignore", "-C", name, &self.target],
                )?,
            };
        } else {
            git(
                path,
                &["switch", "--no-overwrite-ignore", "--detach", &self.target],
            )?;
        }
        if !self.matches(path)? {
            return Err(Error::Operation(
                "checkout did not reach the requested revision".into(),
            ));
        }
        Ok(())
    }
}

enum Prepared {
    Existing(Checkout),
    New(TempDir),
}

fn prepare_new(root: &Path, target: &Path, repo: &Repository) -> Result<TempDir> {
    // Stage on the destination filesystem so publication is a single rename.
    let parent = target
        .ancestors()
        .skip(1)
        .find(|p| p.is_dir())
        .ok_or_else(|| Error::Operation(format!("no parent for {}", target.display())))?;
    let temp = TempDir::new_in(parent)?;
    let url = source(root, &repo.url);
    let dir = temp.path();
    if repo.revision.commit == "HEAD" {
        git(
            root,
            &[
                "clone",
                "--branch",
                &repo.revision.branch,
                "--",
                &url,
                path_str(dir)?,
            ],
        )?;
        Checkout::prepare(dir, repo, false)?.apply(dir)?;
    } else {
        let id = &repo.revision.commit;
        git(
            root,
            &["clone", "--no-checkout", "--", &url, path_str(dir)?],
        )?;
        if resolve(dir, id).is_err() {
            git(dir, &["fetch", "--no-tags", "origin", id])?;
        }
        if resolve(dir, id)? != *id {
            return Err(Error::Operation(format!("not a commit: {id}")));
        }
        git(dir, &["checkout", "--detach", id])?;
    }
    Ok(temp)
}

fn check_vacant(base: &Path, relative: &Path) -> Result<()> {
    let destination = base.join(relative);
    let mut path = base.to_owned();
    for component in relative.components() {
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(meta) if !meta.is_dir() || path == destination => {
                return Err(Error::Operation(format!(
                    "occupied path: {}",
                    path.display()
                )));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

fn check_nested_destinations(prepared: &[(PathBuf, Prepared)]) -> Result<()> {
    // A parent clone can bring tracked files into a previously empty child destination.
    let staged: std::collections::HashMap<_, _> = prepared
        .iter()
        .filter_map(|(path, plan)| match plan {
            Prepared::New(stage) => Some((path.as_path(), stage.path())),
            _ => None,
        })
        .collect();
    for destination in staged.keys() {
        for parent in destination.ancestors().skip(1) {
            if let Some(stage) = staged.get(parent) {
                let relative = destination.strip_prefix(parent).expect("ancestor");
                check_vacant(stage, relative).map_err(|_| {
                    Error::Operation(format!("parent clone occupies {}", destination.display()))
                })?;
            }
        }
    }
    Ok(())
}

fn publish(stage: TempDir, base: &Path, destination: &Path) -> Result<()> {
    check_vacant(
        base,
        destination
            .strip_prefix(base)
            .expect("registered destination"),
    )?;
    fs::create_dir_all(destination.parent().expect("repository has parent"))?;
    renameat_with(CWD, stage.path(), CWD, destination, RenameFlags::NOREPLACE)
        .map_err(|e| Error::io(format!("cannot place {}", destination.display()), e.into()))
}

pub fn run(root: &Path, manifest: &Manifest, group: &str, op: Operation) -> Result<()> {
    if manifest.repos.is_empty() {
        return Err(Error::Usage("no repositories registered".into()));
    }
    let base = manifest.base(root);
    let mut failed = false;
    let mut eligible = Vec::new();
    let mut skipped = 0;
    for path in extras(root, manifest, Some(group))? {
        eprintln!("warning: {path}: unregistered worktree, skipped");
        skipped += 1;
        failed |= manifest.strict;
    }
    let targets: Vec<_> = manifest
        .repos
        .iter()
        .filter(|repo| repo.group == group)
        .collect();
    for &repo in &targets {
        let state = location(root, &base, repo)?;
        let reason = match state {
            Location::Matching => None,
            Location::Missing if matches!(op, Operation::Clone { .. }) => None,
            Location::Missing => Some("not cloned"),
            Location::Different => Some("origin mismatch or unavailable"),
            Location::Occupied => Some("destination is occupied"),
        };
        if let Some(reason) = reason {
            if matches!(op, Operation::Clone { .. }) && matches!(state, Location::Occupied) {
                eprintln!("{}: {reason}", repo.destination);
                failed = true;
            } else {
                eprintln!("warning: {}: {reason}, skipped", repo.destination);
                skipped += 1;
                failed |= manifest.strict;
            }
        } else {
            eligible.push((repo, state));
        }
    }
    if manifest.strict && failed {
        return Err(Error::Operation("workspace check failed".into()));
    }
    if eligible.is_empty() {
        return Err(Error::Operation("no eligible repositories".into()));
    }
    let all_missing = eligible.len() == targets.len()
        && eligible.iter().all(|(_, s)| matches!(s, Location::Missing));
    let recover = match op {
        Operation::Clone { recover: true } if !all_missing => {
            return Err(Error::Usage(
                "--recover requires every destination in the selected group to be absent and available".into(),
            ));
        }
        Operation::Clone { recover: true } => true,
        Operation::Clone { recover: false } if all_missing && crate::cli::interactive() => {
            crate::cli::confirm("Roll back all new clones if any repository fails?")?
        }
        _ => false,
    };
    let mut prepared = Vec::new();
    for (repo, state) in eligible {
        let dest = base.join(&repo.destination);
        let plan = match state {
            Location::Missing => prepare_new(root, &dest, repo).map(Prepared::New),
            _ => Checkout::prepare(&dest, repo, op == Operation::Sync).map(Prepared::Existing),
        };
        match plan {
            Ok(plan) => prepared.push((dest, plan)),
            Err(e) => {
                failed = true;
                eprintln!("{}: {e}", repo.destination);
            }
        }
    }
    if (recover || manifest.strict) && failed {
        return Err(Error::Operation(
            "preparation failed before applying changes".into(),
        ));
    }

    if manifest.strict {
        check_nested_destinations(&prepared)?;
    }

    // Publish parents before nested destinations, and roll them back in reverse order.
    prepared.sort_by_key(|(p, _)| p.components().count());
    let mut installed: Vec<PathBuf> = Vec::new();
    let mut completed = 0;
    for (dest, plan) in prepared {
        let result = match plan {
            Prepared::Existing(checkout) => checkout.apply(&dest),
            Prepared::New(stage) => publish(stage, &base, &dest),
        };
        match result {
            Ok(()) => {
                completed += 1;
                if recover {
                    installed.push(dest);
                } else {
                    println!("ready {}", dest.display());
                }
            }
            Err(error) => {
                eprintln!("{}: {error}", dest.display());
                if recover {
                    for path in installed.iter().rev() {
                        fs::remove_dir_all(path)?;
                    }
                    return Err(Error::Operation(
                        "recovery failed; new clones rolled back".into(),
                    ));
                }
                failed = true;
            }
        }
    }
    for path in installed {
        println!("ready {}", path.display());
    }
    if skipped > 0 {
        println!("Summary: {completed} ready, {skipped} skipped");
    }
    if failed {
        return Err(Error::Operation("one or more repositories failed".into()));
    }
    Ok(())
}
