//! The numbers are checked against git itself, not against a hand-written expectation.

use std::path::{Path, PathBuf};
use std::process::Command;

use gitpulse::{analyze, is_repo, report, Options};

fn scratch(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("gitpulse-{}-{label}-{nanos}", std::process::id()))
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed");
}

fn commit(repo: &Path, author: &str, file: &str, body: &str, message: &str) {
    let path = repo.join(file);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, body).unwrap();
    git(repo, &["add", "-A"]);
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            &format!("user.name={author}"),
            "-c",
            &format!("user.email={author}@example.com"),
            "commit",
            "-q",
            "-m",
            message,
        ])
        .status()
        .expect("git commit runs");
    assert!(status.success());
}

/// A repo with three commits by Ada and one by Grace, touching two files.
fn fixture(label: &str) -> PathBuf {
    let repo = scratch(label);
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    commit(&repo, "Ada", "src/lib.rs", "one\ntwo\nthree\n", "first");
    commit(
        &repo,
        "Ada",
        "src/lib.rs",
        "one\ntwo\nthree\nfour\n",
        "second",
    );
    commit(&repo, "Ada", "README.md", "# Project\n", "docs");
    commit(&repo, "Grace", "src/lib.rs", "one\nthree\nfour\n", "third");
    repo
}

fn git_count(repo: &Path, args: &[&str]) -> usize {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0)
}

#[test]
fn the_commit_count_matches_git() {
    let repo = fixture("count");
    let report = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(
        report.commits,
        git_count(&repo, &["rev-list", "--count", "--no-merges", "HEAD"])
    );
    assert_eq!(report.commits, 4);
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn the_author_table_matches_shortlog() {
    let repo = fixture("authors");
    let report = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(report.authors.len(), 2);
    assert_eq!(report.authors[0].name, "Ada");
    assert_eq!(report.authors[0].commits, 3);
    assert_eq!(report.authors[1].name, "Grace");
    assert_eq!(report.authors[1].commits, 1);
    let out = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args(["shortlog", "-sn", "--no-merges", "HEAD"])
        .output()
        .unwrap();
    let shortlog = String::from_utf8_lossy(&out.stdout);
    let first = shortlog.lines().next().unwrap_or_default();
    assert!(
        first.contains('3') && first.contains("Ada"),
        "shortlog: {shortlog}"
    );
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn one_author_with_most_commits_means_a_bus_factor_of_one() {
    let repo = fixture("busfactor");
    let report = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(report.bus_factor, 1, "3 of 4 commits are Ada's");
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn an_even_split_needs_both_authors() {
    let repo = scratch("even");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    commit(&repo, "Ada", "a.txt", "a\n", "one");
    commit(&repo, "Grace", "b.txt", "b\n", "two");
    let report = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(report.bus_factor, 2, "one commit each covers half only");
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn churn_is_ordered_by_lines_moved() {
    let repo = fixture("churn");
    let report = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(report.churn[0].path, "src/lib.rs");
    assert_eq!(report.churn[0].commits, 3);
    assert_eq!(report.churn[0].authors, 2);
    assert!(report.churn[0].added > report.churn[1].added);
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn a_file_only_one_person_touched_is_a_silo() {
    let repo = fixture("silo");
    let report = analyze(&Options::new(&repo)).unwrap();
    let markdown = report::markdown(&report);
    assert!(markdown.contains("## Knowledge silos"));
    let readme = report.churn.iter().find(|f| f.path == "README.md").unwrap();
    assert_eq!(readme.authors, 1);
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn the_html_report_carries_the_numbers() {
    let repo = fixture("html");
    let report = analyze(&Options::new(&repo)).unwrap();
    let page = report::html(&report);
    assert!(page.contains("<h1>gitpulse:"));
    assert!(page.contains("<b>1</b>bus factor"));
    assert!(page.contains("src/lib.rs"));
    assert!(!page.contains("<script"), "no scripts in the report");
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn since_is_passed_to_git_and_recorded() {
    let repo = fixture("since");
    let mut opts = Options::new(&repo);
    opts.since = Some("2000-01-01".to_string());
    let report = analyze(&opts).unwrap();
    // The fixture's commits are made now, so a 2000 cutoff keeps all of them;
    // git's own count for the same flag has to agree.
    let expected = git_count(
        &repo,
        &[
            "rev-list",
            "--count",
            "--no-merges",
            "--since=2000-01-01",
            "HEAD",
        ],
    );
    assert_eq!(report.commits, expected);
    assert_eq!(report.since.as_deref(), Some("2000-01-01"));
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn a_directory_that_is_not_a_repository_is_rejected() {
    let dir = scratch("notrepo");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!is_repo(&dir));
    assert!(analyze(&Options::new(&dir)).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_mailmap_merges_two_identities_into_one_author() {
    let repo = scratch("mailmap");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    // Two names for one person, as git records them before a .mailmap exists.
    commit(&repo, "Khalil", "a.txt", "a\n", "one");
    commit(&repo, "kahl-desifn", "a.txt", "a\nb\n", "two");
    commit(&repo, "Khalil", "b.txt", "b\n", "three");
    let before = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(before.authors.len(), 2, "two identities before the mailmap");

    std::fs::write(
        repo.join(".mailmap"),
        "Khalil <kahl.desifn@gmail.com> <kahl-desifn@example.com>\n",
    )
    .unwrap();
    git(&repo, &["add", "-A"]);
    let after = analyze(&Options::new(&repo)).unwrap();
    assert_eq!(
        after.authors.len(),
        1,
        "one author after the mailmap: {:?}",
        after.authors
    );
    assert_eq!(after.authors[0].commits, 3);
    let _ = std::fs::remove_dir_all(repo);
}

#[test]
fn top_zero_keeps_no_churn_rows() {
    let repo = fixture("topzero");
    let mut opts = Options::new(&repo);
    opts.top = 0;
    let report = analyze(&opts).unwrap();
    assert!(report.churn.is_empty());
    assert!(
        report.files_touched >= 2,
        "the file count is still reported"
    );
    let _ = std::fs::remove_dir_all(repo);
}
