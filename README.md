# gitpulse

Offline git health report: who carries the repository, which files move most, and which files only one
person has ever touched. One binary, no network, no service. It reads `git log` and writes a Markdown
report or a single HTML page.

```
$ gitpulse analyze ~/code/portwarden --top 3
# gitpulse: portwarden

5 commits from 2026-12-24 to 2026-12-25, +2279 / -37 lines, 22 files touched, 0 merge commit(s).

**Bus factor: 1.** 1 author(s) contributed.

## Authors

| author | commits | share | +lines | -lines |
| --- | --- | --- | --- | --- |
| Khalil | 5 | 100% | 2279 | 37 |

## Churn hotspots

| file | commits | +lines | -lines | authors | top author |
| --- | --- | --- | --- | --- | --- |
| Cargo.lock | 2 | 865 | 4 | 1 | Khalil (100%) |
| README.md | 2 | 184 | 17 | 1 | Khalil (100%) |
| src/tui.rs | 1 | 179 | 0 | 1 | Khalil (100%) |

## Knowledge silos

| file | commits | only author |
| --- | --- | --- |
| Cargo.lock | 2 | Khalil |
| README.md | 2 | Khalil |
```

The same numbers come out of git itself: `git rev-list --count --no-merges HEAD` says 5 and
`git shortlog -sn` says 5 for the same author.

## Why

`git shortlog` tells you who committed. It does not tell you that half the history sits with one person,
that a file has been rewritten twenty times, or that nobody else has ever opened the file everything
depends on. gitpulse answers those three questions from the history you already have, without sending
your code anywhere.

## Quick start

```sh
# the three numbers, in the terminal
gitpulse analyze .

# a single HTML page you can send to someone
gitpulse analyze . --out health.html

# markdown for a pull request comment
gitpulse analyze . --out health.md --top 20

# the last year only, as JSON
gitpulse analyze . --since 12.months --json
```

Requires the `git` binary on `PATH`. Nothing else.

## Commands

| Command | Flags | What it does |
| --- | --- | --- |
| `gitpulse analyze [REPO]` | `--since <git date>`, `--top N`, `--out FILE.md\|FILE.html`, `--json` | Read the history and print or write the report |

`REPO` defaults to `.`. `--since` is passed straight to `git log --since=`, so any form git accepts
works (`12.months`, `2025-01-01`, `1.week.ago`). Exit code `1` with a message when the path is not a
repository or the range has no commits.

## How it works

```mermaid
flowchart LR
    R[(repository)] -->|git log --numstat --date=short| P[parse commits, files, authors]
    P --> A[authors and shares]
    P --> C[churn per file]
    P --> M[commits per month]
    A --> B[bus factor: authors covering half the commits]
    C --> S[silos: one author, two or more commits]
    A --> T[Markdown]
    C --> T
    M --> T
    B --> T
    T --> H[HTML page or terminal]
```

- One `git log --numstat` run per analysis, parsed in memory. No clone, no index file, no cache to
  invalidate.
- The report is a pure function of that parse, so `--json` and the two renderings always agree.

## What the numbers mean

- **Bus factor**: authors sorted by commit count, accumulated until more than half of the commits are
  covered. One author with 3 of 4 commits gives 1; an even split gives 2. It counts people, not lines.
- **Churn**: lines added plus lines deleted per file, over the whole history (or `--since`). It ranks
  files that move, not files that are big.
- **Knowledge silo**: a file in the top churn table whose every commit came from one author, with at
  least two commits. A file touched once is not a silo, it is a file.
- **Commits per month** is the shape of the project over time, printed as a bar chart.

## Accuracy

Every number was checked against git on the same repository: commit counts against
`git rev-list --count`, author counts and order against `git shortlog -sn`, per-file line counts
against `git log --numstat -- <file>`. Raw output is in `docs/evidence/real-repos.txt`.

## Benchmarks

Wall clock around the whole process (spawn, `git log`, parse), median of 7 runs, on 1 vCPU / 1.9 GiB /
Linux 7.3.4. Raw output: `docs/bench.txt`.

| History | Median | Notes |
| --- | --- | --- |
| 20,000 commits, 200 files, 3 authors | 464 ms | 115 MiB peak RSS; the generated history was built with `git fast-import` |
| 47 commits | 8 ms | the state repository |
| 5 commits | 4 ms | portwarden |

The 20,000-commit case was 817 ms before this phase. The merge count used to run a second full
`git log`; it is now `git rev-list --count --merges`, which walks commits without reading any diffs.

## Authors and .mailmap

gitpulse reads the author through git's `.mailmap`-aware placeholder (`%aN`), so one person with
several commit identities counts as one author as soon as a `.mailmap` exists in the repository. This
project's own state repository had three names for one person (`kahl-desifn`, `Khalil`,
`Instinct Agent`); with a two-line `.mailmap` added, the report went from 3 authors to 1, and
`git shortlog -sn` agrees at 47 commits for that one author. No commit was rewritten.

Without a `.mailmap`, every name git recorded is its own author, which is what git itself reports.

## Known limitations

- **Renames are not followed.**
- **A renamed file starts a new churn row.** `git log --follow` is not used because it costs a run per
  file.
- **Binary files count zero lines** but still count as a commit that touched the file.
- **Merge commits are counted separately** and their diffs are excluded, so a merge-heavy history
  under-counts churn.
- **The whole history is held in memory.** 20,000 commits cost 115 MiB; a repository with millions of
  commits was not measured.
- **No per-directory or per-language breakdown.** The unit is the file.
- **UNVERIFIED:** the Windows build compiles in CI and has never been run on Windows by this project.

## Roadmap

- `.mailmap`-aware author merging, with a `--merge-authors` flag.
- Per-directory rollups.
- A `--fail-under-bus-factor N` exit code for CI.
- Rename detection over the top churn files only, where the cost is bounded.

## Development

```
cargo test --all
cargo clippy --all-targets --all-features -- -D warnings
```

The tests build throwaway repositories with two authors and compare the report to `git rev-list`,
`git shortlog` and `git log --numstat`, so the expected numbers come from git rather than from a
constant written by hand.

MIT licensed.
