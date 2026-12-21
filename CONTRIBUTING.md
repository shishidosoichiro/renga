# Contributing to Renga

Before changing code, read [ARCHITECTURE.md](ARCHITECTURE.md) for where things live and which invariants the code relies on.

## Development environment

**Prerequisites**

- Rust, at the version pinned in `rust-toolchain.toml` (`rustup` picks it up automatically, and CI installs the same version)
- `git-cliff` for changelog generation: `cargo install git-cliff`
- `just` for release tasks: `cargo install just`
- `cargo-llvm-cov` for coverage: `cargo install cargo-llvm-cov --locked`

**Build and test**

```sh
cargo build                                # debug build
cargo build --release                      # release build
cargo test                                 # unit + integration tests
cargo test --doc                           # doctests
cargo clippy --all-targets -- -D warnings  # lint (must be clean)
cargo fmt --check                          # format check
cargo doc --no-deps                        # verify doc generation
```

## Coverage

```sh
cargo llvm-cov --summary-only   # summary (check before committing)
cargo llvm-cov --html           # HTML report (target/llvm-cov/)
```

Check coverage both after implementation and after applying review feedback.

## Code quality

Ask the same questions when you write code and when you review it.

- **Every change**: [What to look for in a code review](https://google.github.io/eng-practices/review/reviewer/looking-for.html) from Google Engineering Practices.
- **Changes to the public library API**: the [Rust API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html). The library exposes only `run`, which the binary calls; every module is private, so changing internal code never breaks the library API. Export something from `src/lib.rs` only on purpose, and apply the checklist to it.

The tools enforce the mechanical rules. Clippy rejects `unwrap()` and `expect()` outside tests (`[lints]` in `Cargo.toml`, `clippy.toml`). `#![deny(missing_docs)]` in `src/lib.rs` requires a doc comment on `run`, the only public item. Also write doc comments on items that other modules use (`pub` or `pub(crate)` inside the crate); no tool enforces this.

Renga-specific decisions:

- User-facing errors go to stderr with an `error:` prefix, and the process exits with code 1.
- Errors that renga defines itself (`FbimError`) use `thiserror`; all other errors use `anyhow`.
- Tests that touch the filesystem use a real directory from `tempfile::TempDir`, not mocks. Integration tests live in `tests/` and run the `renga` binary.

## Commit messages

Follow [Conventional Commits](https://www.conventionalcommits.org/). The type is used by git-cliff to group entries in the changelog.

```
<type>[(<scope>)]: <description>
```

| Type | Use when |
|---|---|
| `feat` | Adding or changing user-visible behaviour |
| `fix` | Bug fixes |
| `docs` | Documentation only |
| `test` | Tests only |
| `refactor` | Code restructuring with no behaviour change |
| `style` | Formatting, whitespace |
| `ci` | CI/CD pipeline changes |
| `chore` | Maintenance (deps, release prep, etc.) |

**Agent-internal changes** (`scope: agent`) — changes to `AGENTS.md`, `CLAUDE.md`, `.claude/agents/`, or Claude Code skills that have no effect on the CLI or library. Use `chore(agent):` so git-cliff excludes them from the changelog automatically. Do not use `feat(agent):` or `refactor(agent):` for these changes.

**Breaking changes** — add `!` after the type (`feat!:`) or add a `BREAKING CHANGE:` footer. Include migration steps in the commit body.

**Fixup commits for unreleased work** — when you need to touch up a commit that was added since the last tag but isn't part of the change you're currently committing, don't reach for `fix:`. A `fix:` entry lands in the changelog even though the code it corrects has never shipped. Instead, stack a fixup commit onto its target:

```sh
git commit --fixup <target-SHA>
```

Fixups are squashed into their targets before the release tag (see [Releasing](#releasing)). Reserve `fix:` for bugs in code that was already released in a previous tag. Bugs introduced earlier than the last tag stay as ordinary `fix:` commits.

Use English for the description.

**Write for the reader of the changelog, not the implementer.** The `description` is the exact text that appears in `CHANGELOG.md` via git-cliff. Write it so a user upgrading between versions understands what changed and why it matters — not what internal work was done.

- `feat:` — what the user can now do that they couldn't before
- `fix:` — what specific misbehaviour was corrected

| | Example |
|---|---|
| Bad | `fix: clear release blockers` |
| Bad | `feat: refactor status enum` |
| Good | `fix: skip unparseable issue files instead of aborting` |
| Good | `feat: accept multiple IDs for done/pending/reopen` |

Internal work, issue numbers, and implementation details belong in the commit body, not the subject.

## Dependencies

[Renovate](https://docs.renovatebot.com/) keeps dependencies up to date, configured in `.github/renovate.json`:

- Every Monday before 4 am (Asia/Tokyo), it opens one PR that runs `cargo update` (lock file maintenance). Semver-compatible updates arrive only this way, and `Cargo.toml` is not changed.
- A breaking update (a new major version, or a new minor version before 1.0) gets its own PR, which also raises the requirement in `Cargo.toml`. Check its changelog before merging. Closing such a PR without merging tells Renovate to ignore that version; to postpone it, leave the PR open.
- New stable Rust toolchains in `rust-toolchain.toml` get PRs. GitHub Actions updates come in one weekly PR, with actions pinned to commit digests.
- Commits from these PRs use `chore(deps):`, so they stay out of the changelog.

When a Renovate PR fails CI, find out whether the update broke behaviour that renga relies on, or whether a test pinned down the dependency's old behaviour. Fix it in the same PR.

## Branching

- `main` — always releasable. Direct commits for small fixes are fine; use a feature branch for anything larger.
- Feature branches — name them `<type>/<short-description>`, e.g. `feat/plain-ids`.
- No long-lived branches. Merge or rebase promptly.

## Releasing

Releases follow [Semantic Versioning](https://semver.org/). Because Renga is pre-1.0:

- `0.x.0` — new features or breaking changes
- `0.x.y` — bug fixes only

**Release steps**

1. Make and commit all changes with appropriate Conventional Commit messages.
2. Integrate any fixup commits stacked since the last tag, so the changelog and history reflect the final state:
   ```sh
   # with a previous tag
   GIT_SEQUENCE_EDITOR=true git rebase -i --autosquash $(git describe --tags --abbrev=0)
   # first release (no previous tag)
   GIT_SEQUENCE_EDITOR=true git rebase -i --autosquash $(git rev-list --max-parents=0 HEAD)
   ```
   Only autosquash local, unpushed commits — never rebase commits that are already pushed, as that requires a force push and rewrites shared history.
3. Generate the changelog for the new version:
   ```sh
   just changelog v0.x.0
   ```
   Review the output and edit for clarity before committing. To regenerate, repeat the same command.
4. Bump the version in `Cargo.toml` (and run `cargo build` to update `Cargo.lock`).
5. Commit the changelog and version bump:
   ```sh
   git add CHANGELOG.md Cargo.toml Cargo.lock
   git commit -m "chore(release): prepare for v0.x.0"
   ```
6. Tag the commit:
   ```sh
   git tag v0.x.0
   ```
7. Push with tags:
   ```sh
   git push && git push --tags
   ```

CI picks up the tag and publishes the binary automatically.

## Issues

This repository uses Renga itself for issue tracking.

```sh
renga create "タイトル" --area <area>   # create an issue
renga list                              # list open/pending issues
renga done <N>                          # close an issue
```

Or use the Claude Code skill: `/renga`.

## Pull requests

- Keep PRs focused — one logical change per PR.
- All CI checks must pass before merging.
- Code review uses the questions in [Code quality](#code-quality).
