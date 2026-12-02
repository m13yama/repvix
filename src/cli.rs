use crate::manifest::{Manifest, find_workspace, init, selection};
use crate::worktree::{self, Operation};
use crate::{Error, Result, display, manage, register};
use clap::{Parser, Subcommand, ValueEnum};
use rustix::fs::{FlockOperation, flock};
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "repvix",
    version,
    about = "Manage Git worktrees with named manifests"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create and select an empty default manifest.
    Init {
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "repos")]
        base_path: String,
    },
    /// Register a remote or local repository in the selected manifest.
    Add {
        url: String,
        /// Parent directory below the workspace base path.
        #[arg(long)]
        path: Option<String>,
        #[arg(short, long)]
        branch: Option<String>,
    },
    /// Register existing Git worktrees below the base path.
    Import {
        #[arg(num_args=1.., required_unless_present="regex", conflicts_with="regex")]
        repositories: Vec<PathBuf>,
        #[arg(long, conflicts_with = "regex")]
        url: Option<String>,
        #[arg(long)]
        regex: Option<String>,
        #[arg(short, long)]
        branch: Option<String>,
    },
    /// Remove registrations and keep their worktrees.
    Remove {
        #[arg(num_args=1.., required_unless_present="regex", conflicts_with="regex")]
        repositories: Vec<String>,
        #[arg(long)]
        regex: Option<String>,
    },
    /// Prepare missing and existing worktrees at their declared revisions.
    Clone {
        /// Require every destination to be free and roll back all new clones on failure.
        #[arg(long)]
        recover: bool,
    },
    /// Update existing worktrees to their declared revisions.
    Sync,
    /// List repositories from the selected manifest.
    List,
    /// Compare local worktrees with the selected manifest.
    Status,
    /// List, select, or export manifests.
    Manifest {
        #[command(subcommand)]
        action: Action,
    },
    /// Generate shell completions.
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[derive(Subcommand)]
enum Action {
    /// List available manifests and mark the selected one.
    List,
    /// Select a manifest for subsequent operations.
    Checkout { name: String },
    /// Save a separate manifest and interactively choose whether to pin commits.
    Export {
        name: String,
        /// Record the current commit of every registered worktree without prompting.
        #[arg(long, conflicts_with = "copy")]
        pin: bool,
        /// Copy the selected definition without prompting.
        #[arg(long)]
        copy: bool,
    },
}

#[derive(Clone, ValueEnum)]
enum Shell {
    Bash,
}

pub(crate) fn interactive() -> bool {
    io::stdin().is_terminal()
}

pub(crate) fn confirm(prompt: &str) -> Result<bool> {
    loop {
        eprint!("{prompt} [y/N] ");
        io::stderr().flush()?;
        let mut answer = String::new();
        if io::stdin().read_line(&mut answer)? == 0 {
            return Err(Error::Usage("input ended before a choice was made".into()));
        }
        match answer.trim().to_ascii_lowercase().as_str() {
            "y" => return Ok(true),
            "n" | "" => return Ok(false),
            _ => eprintln!("Enter y or n."),
        }
    }
}

pub fn run() -> Result<()> {
    let command = Cli::parse().command;
    if let Command::Completions { shell: Shell::Bash } = command {
        print!("{}", include_str!("completion.bash"));
        return Ok(());
    }
    let cwd = std::env::current_dir()?;
    let root = if matches!(command, Command::Init { .. }) {
        &cwd
    } else {
        find_workspace(&cwd)?
    };
    // Keep selection, read-modify-write operations and clone publication consistent between repvix processes.
    let lock = File::open(root)?;
    let read_only = matches!(
        command,
        Command::List
            | Command::Status
            | Command::Manifest {
                action: Action::List
            }
    );
    let mode = if read_only {
        FlockOperation::LockShared
    } else {
        FlockOperation::LockExclusive
    };
    flock(&lock, mode).map_err(|e| Error::io("locking workspace", e.into()))?;
    match command {
        Command::Init { name, base_path } => init(root, name, base_path),
        Command::Manifest {
            action: Action::List,
        } => manage::list(root),
        Command::Manifest {
            action: Action::Checkout { name },
        } => manage::checkout(root, &name),
        command => {
            let name = selection(root)?.ok_or_else(|| {
                Error::Usage("no active manifest; use repvix manifest checkout <name>".into())
            })?;
            let mut manifest = Manifest::load(root, &name)?;
            match command {
                Command::Add { url, path, branch } => {
                    register::add(root, &name, &mut manifest, url, path, branch)
                }
                Command::Import {
                    repositories,
                    regex,
                    url,
                    branch,
                } => register::import(root, &name, &mut manifest, repositories, regex, url, branch),
                Command::Remove {
                    repositories,
                    regex,
                } => register::remove(root, &name, &mut manifest, repositories, regex),
                Command::Clone { recover } => {
                    worktree::run(root, &manifest, Operation::Clone { recover })
                }
                Command::Sync => worktree::run(root, &manifest, Operation::Sync),
                Command::List => display::list(&manifest),
                Command::Status => display::status(root, &manifest),
                Command::Manifest {
                    action: Action::Export { name, pin, copy },
                } => manage::export(
                    root,
                    &name,
                    manifest,
                    if pin {
                        Some(true)
                    } else if copy {
                        Some(false)
                    } else {
                        None
                    },
                ),
                _ => unreachable!(),
            }
        }
    }
}
