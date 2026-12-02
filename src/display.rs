use crate::{Error, Result};
use std::io::{self, IsTerminal, Write};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellStyle {
    Plain,
    Header,
    Accent,
    Muted,
    Good,
    Warning,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TableCell {
    text: String,
    style: CellStyle,
}

impl TableCell {
    fn new(text: impl Into<String>, style: CellStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    fn plain(text: impl Into<String>) -> Self {
        Self::new(text, CellStyle::Plain)
    }
}

fn write_table<const COLUMNS: usize>(
    output: &mut dyn Write,
    headers: [&str; COLUMNS],
    rows: &[[TableCell; COLUMNS]],
    color: bool,
) -> Result<()> {
    let mut widths = headers.map(|header| header.chars().count());
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.text.chars().count());
        }
    }

    for (index, header) in headers.iter().enumerate() {
        write_styled(output, header, CellStyle::Header, color)?;
        write_column_gap(
            output,
            widths[index] - header.chars().count(),
            index,
            COLUMNS,
        )?;
    }
    writeln!(output).map_err(|error| Error::io("failed to write output", error))?;

    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            write_styled(output, &cell.text, cell.style, color)?;
            write_column_gap(
                output,
                widths[index] - cell.text.chars().count(),
                index,
                COLUMNS,
            )?;
        }
        writeln!(output).map_err(|error| Error::io("failed to write output", error))?;
    }
    Ok(())
}

fn write_column_gap(
    output: &mut dyn Write,
    padding: usize,
    index: usize,
    columns: usize,
) -> Result<()> {
    if index + 1 == columns {
        return Ok(());
    }
    write!(output, "{:width$}", "", width = padding + 2)
        .map_err(|error| Error::io("failed to write output", error))
}

fn write_styled(output: &mut dyn Write, text: &str, style: CellStyle, color: bool) -> Result<()> {
    let escape = match style {
        CellStyle::Plain => "",
        CellStyle::Header => "\x1b[1m",
        CellStyle::Accent => "\x1b[1;36m",
        CellStyle::Muted => "\x1b[2m",
        CellStyle::Good => "\x1b[32m",
        CellStyle::Warning => "\x1b[33m",
        CellStyle::Bad => "\x1b[31m",
    };
    if color && !escape.is_empty() {
        write!(output, "{escape}{text}\x1b[0m")
    } else {
        write!(output, "{text}")
    }
    .map_err(|error| Error::io("failed to write output", error))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct GitStatusSummary {
    branch: Option<String>,
    oid: Option<String>,
    upstream: Option<String>,
    ahead: usize,
    behind: usize,
    staged: usize,
    modified: usize,
    untracked: usize,
    conflicts: usize,
}

impl GitStatusSummary {
    fn has_changes(&self) -> bool {
        self.staged + self.modified + self.untracked + self.conflicts > 0
    }

    fn display_branch(&self) -> String {
        match self.branch.as_deref() {
            Some("(detached)") => self
                .oid
                .as_deref()
                .filter(|oid| !oid.starts_with('('))
                .map(|oid| format!("detached@{}", &oid[..oid.len().min(7)]))
                .unwrap_or_else(|| "detached".into()),
            Some(branch) => branch.into(),
            None => "-".into(),
        }
    }

    fn display_sync(&self) -> String {
        if self.upstream.is_none() {
            return "-".into();
        }
        match (self.ahead, self.behind) {
            (0, 0) => "up to date".into(),
            (ahead, 0) => format!("↑{ahead}"),
            (0, behind) => format!("↓{behind}"),
            (ahead, behind) => format!("↑{ahead} ↓{behind}"),
        }
    }

    fn display_changes(&self) -> String {
        let mut changes = Vec::new();
        if self.staged > 0 {
            changes.push(format!("{} staged", self.staged));
        }
        if self.modified > 0 {
            changes.push(format!("{} modified", self.modified));
        }
        if self.untracked > 0 {
            changes.push(format!("{} untracked", self.untracked));
        }
        if self.conflicts > 0 {
            changes.push(format!("{} conflicted", self.conflicts));
        }
        if changes.is_empty() {
            "-".into()
        } else {
            changes.join(", ")
        }
    }
}

fn parse_git_status(source: &str) -> GitStatusSummary {
    let mut summary = GitStatusSummary::default();
    for line in source.lines() {
        if let Some(value) = line.strip_prefix("# branch.oid ") {
            summary.oid = Some(value.into());
        } else if let Some(value) = line.strip_prefix("# branch.head ") {
            summary.branch = Some(value.into());
        } else if let Some(value) = line.strip_prefix("# branch.upstream ") {
            summary.upstream = Some(value.into());
        } else if let Some(value) = line.strip_prefix("# branch.ab ") {
            for count in value.split_ascii_whitespace() {
                if let Some(ahead) = count.strip_prefix('+') {
                    summary.ahead = ahead.parse().unwrap_or(0);
                } else if let Some(behind) = count.strip_prefix('-') {
                    summary.behind = behind.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("1 ") || line.starts_with("2 ") {
            if let Some(status) = line.split_ascii_whitespace().nth(1) {
                let mut status = status.chars();
                if status.next().is_some_and(|value| value != '.') {
                    summary.staged += 1;
                }
                if status.next().is_some_and(|value| value != '.') {
                    summary.modified += 1;
                }
            }
        } else if line.starts_with("u ") {
            summary.conflicts += 1;
        } else if line.starts_with("? ") {
            summary.untracked += 1;
        }
    }
    summary
}

use crate::git::{Location, extras, git, location};
use crate::manifest::Manifest;
use std::path::Path;

fn color() -> bool {
    io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
}

pub fn list(manifest: &Manifest) -> Result<()> {
    let rows = manifest
        .repos
        .iter()
        .map(|repo| {
            [
                TableCell::new(&repo.destination, CellStyle::Accent),
                TableCell::plain(&repo.group),
                TableCell::plain(&repo.revision.branch),
                TableCell::plain(&repo.revision.commit),
                TableCell::new(&repo.url, CellStyle::Muted),
            ]
        })
        .collect::<Vec<_>>();
    write_table(
        &mut io::stdout().lock(),
        ["DESTINATION", "GROUP", "BRANCH", "COMMIT", "REMOTE"],
        &rows,
        color(),
    )
}

pub fn status(root: &Path, manifest: &Manifest) -> Result<()> {
    let mut rows = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    let base = manifest.base(root);
    for repo in &manifest.repos {
        let place = location(root, &base, repo)?;
        let path = base.join(&repo.destination);
        let mut summary = GitStatusSummary::default();
        let mut differences = Vec::new();
        match place {
            Location::Missing => differences.push("not cloned".to_owned()),
            Location::Occupied => differences.push("destination occupied".to_owned()),
            Location::Matching | Location::Different => {
                if matches!(place, Location::Different) {
                    differences.push("origin mismatch".into());
                }
                summary = parse_git_status(&git(
                    &path,
                    &[
                        "status",
                        "--porcelain=v2",
                        "--branch",
                        "--untracked-files=normal",
                    ],
                )?);
                let expected = if repo.revision.commit == "HEAD" {
                    if summary.branch.as_deref() != Some(&repo.revision.branch) {
                        differences.push(format!("expected branch {}", repo.revision.branch));
                    }
                    git(
                        &path,
                        &[
                            "rev-parse",
                            "--verify",
                            &format!("refs/remotes/origin/{}^{{commit}}", repo.revision.branch),
                        ],
                    )
                    .ok()
                } else {
                    if summary.branch.as_deref() != Some("(detached)") {
                        differences.push("expected detached HEAD".into());
                    }
                    Some(repo.revision.commit.clone())
                };
                match expected {
                    None => differences.push("missing remote-tracking branch".into()),
                    Some(id) if summary.oid.as_ref() != Some(&id) => {
                        differences.push(format!("expected commit {id}"))
                    }
                    _ => {}
                }
            }
        }
        let (state, style) = if !differences.is_empty() {
            (differences.join(", "), CellStyle::Bad)
        } else if summary.has_changes() {
            ("changed".into(), CellStyle::Warning)
        } else {
            ("clean".into(), CellStyle::Good)
        };
        let category = if !differences.is_empty() {
            "mismatched"
        } else {
            state.as_str()
        };
        *counts.entry(category.to_owned()).or_insert(0usize) += 1;
        rows.push([
            TableCell::new(&repo.destination, CellStyle::Accent),
            TableCell::plain(&repo.group),
            TableCell::plain(summary.display_branch()),
            TableCell::plain(summary.display_sync()),
            TableCell::new(state, style),
            TableCell::plain(summary.display_changes()),
        ]);
    }
    for path in extras(root, manifest, None)? {
        *counts.entry("unregistered".into()).or_default() += 1;
        rows.push([
            TableCell::new(path, CellStyle::Accent),
            TableCell::plain("-"),
            TableCell::plain("-"),
            TableCell::plain("-"),
            TableCell::new("unregistered", CellStyle::Warning),
            TableCell::plain("-"),
        ]);
    }
    write_table(
        &mut io::stdout().lock(),
        ["DESTINATION", "GROUP", "BRANCH", "SYNC", "STATE", "CHANGES"],
        &rows,
        color(),
    )?;
    let summary = counts
        .into_iter()
        .map(|(label, n)| format!("{n} {label}"))
        .collect::<Vec<_>>();
    if !summary.is_empty() {
        println!("Summary: {}", summary.join(", "));
    }
    Ok(())
}
