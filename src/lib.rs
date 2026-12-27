//! Read a git repository's history and turn it into a health report.
//!
//! The work is done by the `git` binary, not by a bundled library: one
//! `git log --numstat` run per analysis, parsed here. That keeps the crate free
//! of C dependencies and makes every number easy to check by hand with
//! `git shortlog` and `git log`.

pub mod report;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::Serialize;

/// Options for one analysis.
#[derive(Debug, Clone)]
pub struct Options {
    /// Repository working tree or bare path.
    pub repo: PathBuf,
    /// `--since` value handed to git, e.g. `12.months` or `2025-01-01`.
    pub since: Option<String>,
    /// How many rows the churn table keeps.
    pub top: usize,
}

impl Options {
    /// Options for `repo` with the defaults the CLI uses.
    #[must_use]
    pub fn new(repo: impl Into<PathBuf>) -> Self {
        Self {
            repo: repo.into(),
            since: None,
            top: 10,
        }
    }
}

/// One author's share of the history.
#[derive(Debug, Clone, Serialize)]
pub struct AuthorShare {
    pub name: String,
    pub commits: usize,
    pub added: u64,
    pub deleted: u64,
    /// Share of all commits, 0.0 to 1.0.
    pub share: f64,
}

/// How much a file moves.
#[derive(Debug, Clone, Serialize)]
pub struct FileChurn {
    pub path: String,
    pub commits: usize,
    pub added: u64,
    pub deleted: u64,
    pub authors: usize,
    /// Share of the file's commits made by its most frequent author.
    pub top_author_share: f64,
    pub top_author: String,
}

/// Everything the report shows.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub repo: String,
    pub commits: usize,
    pub merge_commits: usize,
    pub authors: Vec<AuthorShare>,
    /// How many authors it takes to reach half of the commits.
    pub bus_factor: usize,
    pub churn: Vec<FileChurn>,
    pub first_commit: String,
    pub last_commit: String,
    pub added: u64,
    pub deleted: u64,
    pub commits_per_month: Vec<(String, usize)>,
    pub files_touched: usize,
    pub since: Option<String>,
}

struct RawCommit {
    author: String,
    date: String,
    files: Vec<(String, u64, u64)>,
}

/// Run `git log` and parse it.
fn read_commits(opts: &Options) -> Result<Vec<RawCommit>> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(&opts.repo)
        .arg("log")
        .arg("--numstat")
        .arg("--no-merges")
        .arg("--date=short");
    if let Some(since) = &opts.since {
        cmd.arg(format!("--since={since}"));
    }
    cmd.arg("--pretty=format:%x01%aN%x02%ad%x02%H");
    let out = cmd.output().with_context(|| {
        format!(
            "running git log in {} (is git installed?)",
            opts.repo.display()
        )
    })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("git log failed in {}: {}", opts.repo.display(), err.trim());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut commits = Vec::new();
    for record in text.split('\u{1}') {
        let record = record.trim_start_matches('\n');
        if record.trim().is_empty() {
            continue;
        }
        let mut lines = record.lines();
        let header = lines.next().unwrap_or_default();
        let mut fields = header.split('\u{2}');
        let author = fields.next().unwrap_or("unknown").to_string();
        let date = fields.next().unwrap_or("").to_string();
        let mut files = Vec::new();
        for line in lines {
            let mut parts = line.split('\t');
            let (Some(added), Some(deleted), Some(path)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            // A binary file reports `-` for both counts; count it as zero lines.
            let added = added.parse::<u64>().unwrap_or(0);
            let deleted = deleted.parse::<u64>().unwrap_or(0);
            files.push((path.to_string(), added, deleted));
        }
        commits.push(RawCommit {
            author,
            date,
            files,
        });
    }
    Ok(commits)
}

/// Count the merge commits, which is cheaper than a second full `git log`.
fn count_merges(opts: &Options) -> Result<usize> {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(&opts.repo)
        .arg("rev-list")
        .arg("--count")
        .arg("--merges")
        .arg("HEAD");
    if let Some(since) = &opts.since {
        cmd.arg(format!("--since={since}"));
    }
    let out = cmd
        .output()
        .context("running git rev-list --count --merges")?;
    if !out.status.success() {
        return Ok(0);
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0))
}

/// Analyse a repository.
///
/// # Errors
///
/// Returns an error when git is missing, the path is not a repository, or the
/// history cannot be read.
pub fn analyze(opts: &Options) -> Result<Report> {
    let commits = read_commits(opts)?;
    let merge_commits = count_merges(opts)?;
    if commits.is_empty() {
        bail!(
            "no commits found in {} for the requested range",
            opts.repo.display()
        );
    }

    let mut by_author: BTreeMap<String, (usize, u64, u64)> = BTreeMap::new();
    let mut by_file: BTreeMap<String, (usize, u64, u64, BTreeMap<String, usize>)> = BTreeMap::new();
    let mut by_month: BTreeMap<String, usize> = BTreeMap::new();
    let mut added = 0;
    let mut deleted = 0;
    let mut first = String::new();
    let mut last = String::new();

    for commit in &commits {
        if first.is_empty() || commit.date < first {
            first = commit.date.clone();
        }
        if commit.date > last {
            last = commit.date.clone();
        }
        let month = commit.date.chars().take(7).collect::<String>();
        *by_month.entry(month).or_default() += 1;
        let entry = by_author.entry(commit.author.clone()).or_default();
        entry.0 += 1;
        for (path, a, d) in &commit.files {
            entry.1 += a;
            entry.2 += d;
            added += a;
            deleted += d;
            let file = by_file.entry(path.clone()).or_default();
            file.0 += 1;
            file.1 += a;
            file.2 += d;
            *file.3.entry(commit.author.clone()).or_default() += 1;
        }
    }

    let total = commits.len();
    let mut authors: Vec<AuthorShare> = by_author
        .into_iter()
        .map(|(name, (commits, added, deleted))| AuthorShare {
            name,
            commits,
            added,
            deleted,
            share: commits as f64 / total as f64,
        })
        .collect();
    authors.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));

    // The bus factor is how many authors it takes to cover more than half of the
    // commits: the number of people who could vanish before the project stalls.
    let mut covered = 0;
    let mut bus_factor = 0;
    for author in &authors {
        if covered * 2 > total {
            break;
        }
        covered += author.commits;
        bus_factor += 1;
    }

    let mut churn: Vec<FileChurn> = by_file
        .into_iter()
        .map(|(path, (commits, added, deleted, owners))| {
            let mut owners: Vec<(String, usize)> = owners.into_iter().collect();
            owners.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let (top_author, top_commits) = owners.first().cloned().unwrap_or_default();
            FileChurn {
                path,
                commits,
                added,
                deleted,
                authors: owners.len(),
                top_author_share: top_commits as f64 / commits.max(1) as f64,
                top_author,
            }
        })
        .collect();
    let files_touched = churn.len();
    churn.sort_by(|a, b| {
        (b.added + b.deleted)
            .cmp(&(a.added + a.deleted))
            .then_with(|| b.commits.cmp(&a.commits))
            .then_with(|| a.path.cmp(&b.path))
    });
    churn.truncate(opts.top);

    let repo = opts.repo.file_name().map_or_else(
        || opts.repo.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    );

    Ok(Report {
        repo,
        commits: total,
        merge_commits,
        authors,
        bus_factor,
        churn,
        first_commit: first,
        last_commit: last,
        added,
        deleted,
        commits_per_month: by_month.into_iter().collect(),
        files_touched,
        since: opts.since.clone(),
    })
}

/// True when `path` looks like a git repository.
#[must_use]
pub fn is_repo(path: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("rev-parse")
        .arg("--git-dir")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}
