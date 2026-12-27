# Verification log

Every claim in the README comes from a command run in this environment. Raw output is in
`docs/evidence/` and `docs/bench.txt`.

## What was verified

| Claim | How | Evidence |
| --- | --- | --- |
| Commit counts match git | report vs `git rev-list --count --no-merges HEAD` on a fixture, on keeplocal and on a 20,000-commit repository | `tests/analyze.rs`, `docs/evidence/real-repos.txt` |
| Author counts and order match git | report vs `git shortlog -sn --no-merges HEAD`, same three repositories | `tests/analyze.rs`, `docs/evidence/real-repos.txt` |
| Per-file line counts match git | the fixture's churn row compared with `git log --numstat -- <file>` | `docs/evidence/real-repos.txt`, `tests/analyze.rs` |
| Bus factor is the authors covering half the commits | 3-of-4 commits gives 1; an even split gives 2 | `tests/analyze.rs` |
| A `.mailmap` merges identities without rewriting history | keeplocal: 3 authors before, 1 after, `git shortlog` agrees; the test builds the same case from scratch | `docs/evidence/real-repos.txt`, `tests/analyze.rs` |
| The report survives a large history | 20,000 commits, 200 files, 3 authors generated with `git fast-import`: 464 ms, 115 MiB, numbers match git | `docs/bench.txt`, `docs/evidence/real-repos.txt` |
| Markdown and HTML carry the same numbers | both rendered from one `Report`; the HTML is asserted to contain the bus factor and the top file | `tests/analyze.rs` |
| A directory that is not a repository is refused | `/memory` here is mounted without `.git`; the binary exits with an error naming the path | `docs/evidence/real-repos.txt` |
| `--out` refuses an unknown extension | `.md` and `.html` only | `src/main.rs` (`bail!`) |
| `--top 0` keeps no churn rows but still counts files | fixture with two files | `tests/analyze.rs` |
| The published Linux binary runs | downloaded `gitpulse-x86_64-unknown-linux-musl.tar.gz` from the v0.1.0 release and ran `--version`, `analyze` on a two-author fixture, `--out` to HTML and Markdown, and the not-a-repository path; `file` says `static-pie linked` | `docs/evidence/release.txt` |

## Not verified

- **Windows.** The zip builds in CI and was never executed on Windows. macOS is not built at all (the
  runners are cancelled in the queue for this account).
- **A history with real merge commits.** Every repository measured here is linear, so the merge count
  (`git rev-list --count --merges`) is exercised only against a value of 0 and the fixture tests.
- **A history past 20,000 commits.** That is the largest measured.
- **The HTML page in a browser.** It is asserted as text; nobody opened it.
- **Per-file line counts on binary files.** `--numstat` reports `-` for those and gitpulse counts them
  as zero lines; no repository here has one in its history.

## Research Protocol notes

- **`%an` does not read `.mailmap`.** The first mailmap implementation kept reporting two authors,
  because the pretty format used `%an`, which is the recorded name. `%aN` is the placeholder that
  resolves through the mailmap, and `git shortlog` applies the mailmap by default, which is why the
  two disagreed. The test now pins the merge.
- **The merge count cost a second full log.** `merge_commits` was computed by running `git log` again
  with merges included and subtracting. On the 20,000-commit history that was 817 ms; counting with
  `git rev-list --count --merges` brought it to 464 ms.
- **`--since` with a future date is not a filter.** A test that expected an empty range failed: git
  returned commits for `--since=2999-01-01`. The test now compares against git's own count for the same
  flag instead of assuming what git does.

## Known limits at 0.1.0

- Renames start a new churn row.
- The whole history is held in memory (115 MiB at 20,000 commits).
- No per-directory rollups, no CI gate flag.
