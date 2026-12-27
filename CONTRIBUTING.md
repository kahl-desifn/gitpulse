# Contributing

Bug reports and focused pull requests are welcome.

## Before you send a change

```
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
```

The tests build throwaway repositories with `git` and compare the report against `git rev-list`,
`git shortlog` and `git log --numstat`, so a change to the parsing or the arithmetic has to keep those
agreements. CI runs the same comparison against the repository itself.

## Ground rules

- **A number is only correct if git agrees.** If you add a metric, add a test that derives the expected
  value from a git command rather than from a constant written by hand.
- **Keep it one process and one `git log`.** The tool is fast because it reads the history once. A
  second full pass has to earn its place; the merge count did not, and was replaced by
  `git rev-list --count --merges`.
- **Author identity goes through `.mailmap`.** Read authors with `%aN`, never `%an`, or a repository
  with a mailmap will report the same person twice.
- **No new runtime dependency without a reason** in the pull request.

## Style

`rustfmt` and `clippy` decide formatting and lints. Comments explain why. Doc comments on public items.

## Reporting a bug

Include the command, the output of `git rev-list --count --no-merges HEAD`, and whether the repository
has a `.mailmap`. A bus factor that looks wrong is usually an identity problem, not arithmetic.

MIT licensed contributions; by sending a pull request you agree to license it under the same terms.
