//! gitpulse: bus factor, churn hotspots and knowledge silos from `git log`.

use std::io::Write;
use std::path::PathBuf;

use anyhow::{bail, Result};
use clap::{Parser, Subcommand};

use gitpulse::{analyze, is_repo, report, Options};

#[derive(Parser)]
#[command(
    name = "gitpulse",
    version,
    about = "Offline git health report: bus factor, churn, silos"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Analyse a repository and print the report
    Analyze {
        /// Path to the repository
        #[arg(default_value = ".")]
        repo: PathBuf,
        /// Only commits since this point, in git's own syntax (12.months, 2025-01-01)
        #[arg(long)]
        since: Option<String>,
        /// How many churn rows to keep
        #[arg(long, default_value_t = 10)]
        top: usize,
        /// Write a report file; the format follows the extension (.md or .html)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Print JSON instead of a text report
        #[arg(long)]
        json: bool,
    },
}

fn out(text: &str) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze {
            repo,
            since,
            top,
            out: out_path,
            json,
        } => {
            if !is_repo(&repo) {
                bail!("{} is not a git repository", repo.display());
            }
            let opts = Options { repo, since, top };
            let report = analyze(&opts)?;
            if json {
                out(&format!("{}\n", serde_json::to_string_pretty(&report)?))?;
                return Ok(());
            }
            if let Some(path) = out_path {
                let body = match path.extension().and_then(|e| e.to_str()) {
                    Some("html") | Some("htm") => report::html(&report),
                    Some("md") | Some("markdown") => report::markdown(&report),
                    _ => bail!("give --out a .md or .html file name"),
                };
                std::fs::write(&path, body)?;
                out(&format!(
                    "wrote {} ({} commits, bus factor {})\n",
                    path.display(),
                    report.commits,
                    report.bus_factor
                ))?;
                return Ok(());
            }
            out(&report::markdown(&report))?;
        }
    }
    Ok(())
}
