# Architecture

This document describes the high-level architecture of renga: where things live and which rules the code relies on. It only covers things that rarely change. If you make a change that contradicts something written here, update this document in the same commit.

## Overview

Renga is a command-line tool that keeps each issue as a Markdown file with YAML frontmatter under an issues directory, and its commands list, show, create, edit, and move those files.

Renga talks to two things only: the filesystem and the terminal. It reads the issues directory and an optional `.renga.yml` at the project root. It writes issue files, the status directories that hold them, and a generated index, `issues/README.md`. It has no database, no server, and no network access.

An issue is either a single file (`issues/open/12-fix-login.md`) or a directory-based issue (`issues/open/15-add-export/README.md`) whose directory can also hold attachments. Issue files sit in one directory per status. The full layout, including the optional area level, is described in [spec.md](spec.md).

Other documents:

- What each command does, and what each frontmatter key means: [spec.md](spec.md)
- How to install and use renga: [README.md](README.md)
- How to build, test, and release: [CONTRIBUTING.md](CONTRIBUTING.md)

## Layers

The code is split into layers by what each part may touch. Decisions about issues live in a core with no side effects. The code that touches the filesystem and the terminal wraps around that core (functional core, imperative shell).

| Layer | What it holds | What it may touch |
|---|---|---|
| domain | Issues, statuses, priorities, labels, the rules for status changes, how YAML is read, and frontmatter edits that take text and return text | Nothing: no files, no clock, no environment, no terminal |
| store | Where issue files belong and how they are named (IDs, slugs, status and area directories); finding, numbering, moving, and writing issue files; generating and writing `issues/README.md`; reading `.renga.yml`; finding the project root; `Context` and `FbimError` | The filesystem and the current directory |
| commands | One handler per subcommand, and helpers that several handlers share. A handler calls the store and the domain, prints the result, and decides the exit code | The terminal, the clock, and the user's `$EDITOR`; the filesystem only through the store |
| cli | The clap definitions: `Cli`, `Command`, and one `*Args` struct per subcommand | Nothing |
| entry | `main` in `main.rs` and `run` in `lib.rs`: parse the arguments, build `Context`, and call a handler. `help` is answered here | The terminal, and whatever the layers below touch |

Dependencies point downward: entry, commands, store, domain, from top to bottom. A layer may use any layer below it, and never a layer above it. The domain depends on no other module of the crate, and receives settings such as `group_by` as values, not as `Config`. The cli layer sits outside this order: it depends on no other module, and the entry layer and the handlers use its types as plain data.

**Architecture invariant:** only the commands and the entry layer print. The domain and the store report a warning by returning it as a value, and the handler decides how to show it.

**Architecture invariant:** only the commands layer reads the clock. It reads the time once per change and passes it down, so the domain's rules are tested with fixed times.

**Architecture invariant:** code that depends on how issues are stored belongs to the store, even when it only builds a path or parses a file name. Examples are `canonical_status_dir`, `make_slug`, and reading an ID from a file name. The domain takes the ID from its caller. Code goes to the domain only if it would hold for issues stored anywhere.

`Context` and `FbimError` belong to the store because they describe where the issues are and whether one was found.

`tests/layers.rs` checks the domain, the store, and the commands for code these rules forbid, such as file access in the domain, printing in the domain or the store, or file access in the commands other than through the store. The check reads the source as text, so it catches the usual spellings rather than every possible one.

## Code map

Each layer has its own place in `src/`: `src/domain/`, `src/store/`, and `src/commands/` hold one layer each, `src/cli.rs` is the cli layer, and `src/main.rs` and `src/lib.rs` are the entry layer. A command runs through these calls:

```
main.rs  main                  prints any returned error and exits with code 1
  → lib.rs  run                finds the project root, loads .renga.yml, builds Context
    → commands/<name>.rs  run  does the work through the store and the domain
```

### `src/cli.rs`

The clap definitions: `Cli`, the `Command` enum, and one `*Args` struct per subcommand. The hidden `__complete` subcommand serves dynamic shell completion; `commands/completions.rs` implements it.

### `src/lib.rs`

`run` dispatches to the command handlers. It is the only public item of the library: every module is private, the `renga` binary is the only caller of `run`, and tools read issues through `list --json` and `show --json`.

### `src/domain/`

The `Issue` type with its `Status` and `Priority` (`issue.rs`), label rules and the label filter of `list` (`label.rs`), the text of an issue file split into frontmatter and body (`document.rs`), finding the title heading with `pulldown-cmark` (`markdown.rs`), editing the YAML of the frontmatter (`frontmatter.rs`), and `yaml.rs`, through which both frontmatter and `.renga.yml` are parsed, so that both follow the same YAML rules. Reading tolerates a repeated key that the target type does not name; the checks around a frontmatter edit reject any repeated key. `Issue::from_document` builds an issue from the text of its file; the caller passes in the ID and the fallback title, which come from the file name. A path reaches the domain only as a value: an issue keeps its path, and error messages name it, but the domain never opens it.

**Architecture invariant:** `IssueDocument::parse` is the only code that decides where the frontmatter ends and the body begins, and `IssueDocument::edit` and `IssueDocument::new_file` are the only code that puts the text of an issue file together. A command collects all its changes to a file in one `DocumentEdit` and applies them at once. Text that renga writes into a body goes through one rule, `trim_blank_lines`, and every line renga writes ends with the file's own line break, except that yaml-edit picks the line break of the lines it adds to the frontmatter of a file that mixes the two.

**Architecture invariant:** frontmatter is edited as YAML through a lossless syntax tree (the `yaml-edit` crate), never as lines of text. Only the values an edit touches change; comments, key order, keys that renga does not know, and the formatting of other keys survive. A value is replaced whole whatever its YAML style, and an edit whose result would not parse back is refused. Frontmatter that is not valid YAML is not edited.

**Architecture invariant:** every status change goes through `FieldEdit::Status`, which also writes the times a change records (`started_at`, `closed_at`). This keeps `closed_at` present only while an issue is done, whichever command changed the status. The time it writes comes from its caller (see Layers).

**Architecture invariant:** the ID lives only in the file name, and the title lives only in the body's first H1 heading. Neither is stored in frontmatter.

### `src/store/`

`Context` (`mod.rs`) carries the project root, the issues directory, and the loaded `Config` to the handlers, tells whether the issues directory and its status directories exist, and creates the status directories. `FbimError` holds the errors specific to renga, such as an unknown issue ID; its name comes from the project's former name, File-Based Issue Management.

- `find.rs`: the lookup functions `find_issue_files`, `find_only_issue`, `find_active_issue`, and `find_editable_issue`; `all_issues`, which lists issues; `legacy_flat_issue_files`, which finds issue files left directly in the issues directory; `next_id`; `read_issue_file`, through which commands read an issue file; and `parse_issue` and `load_issue`, which read the ID and fallback title from the file name and call `Issue::from_document`.
- `layout.rs`: file names (IDs and slugs) and the directory each issue belongs in.
- `write.rs`: creating, rewriting, and moving an issue file, and converting it between the flat and directory forms.
- `project.rs` and `config.rs`: `find_project_root` walks up from the current directory. It stops at the first directory that contains `.renga.yml` or `issues/`, and checks `.renga.yml` first in each directory. `Config` is the parsed `.renga.yml`; its `Defaults` hold the values used when a flag is omitted.
- `readme.rs`: generates `issues/README.md` from the parsed issues.

**Architecture invariant:** frontmatter `status` is meant to be the source of truth, and the status directory mirrors it. Lookup by ID is the one place that looks at the directory first: whether an issue counts as done is decided by whether it sits under `done/`. A file under `done/` whose frontmatter says it is active is the only mismatch that lookup resolves in favor of the frontmatter.

**Architecture invariant:** code that walks the issues tree never descends into a directory-based issue. Files inside it are attachments, even when their names look like issue files.

**Architecture invariant:** the commands `done`, `pending`, and `in-progress` look issues up with `find_active_issue`, so they never act on a done issue. `reopen` must find done issues, so it uses `find_only_issue`, which finds an issue in any status. Field edits (`update`, `edit`) use `find_editable_issue`, which accepts both active and done issues. All of these, and `show`, go through `find_only_issue`, so a command never picks one of several files that share an ID by the order it finds them in.

**Architecture invariant:** renga never builds a directory layout that its own `create` would reject. `canonical_status_dir` enforces this: when an area cannot serve as a directory name, the issue is placed without the area level.

**Architecture invariant:** `issues/README.md` is output only; renga never reads it back. Every command that writes issue files regenerates it.

### `src/commands/`

One file per subcommand, each with a `run` function that `lib.rs` calls. Helpers that several handlers share, such as `now_rfc3339`, live in `mod.rs`. Helpers for the commands whose only job is to move an issue to another status (`done`, `pending`, `in-progress`, `reopen`) live in `transition.rs`.

### `tests/integration.rs`

End-to-end tests that run the compiled binary. See Testability below.

### Boundaries

Renga deliberately has no network access, no locking, no git integration, no re-serialization of frontmatter, and no abstraction over storage.

- **No network.** All state is in the working tree. Sharing issues is the job of git or whatever syncs the files.
- **No locking.** Two renga processes writing to the same issues directory at the same time can race. For example, two `create` calls can pick the same next ID. Renga assumes one writer at a time.
- **No git integration.** Renga moves and edits files but never stages or commits them. The user decides when and how to commit.
- **No re-serialization of frontmatter.** Renga never rebuilds frontmatter from parsed data; it edits the syntax tree in place. A key that renga rewrites may change style (a block list of labels becomes `[a, b]`), but nothing else in the frontmatter is reformatted.
- **No abstraction over storage.** The store works on the filesystem directly; there is no trait for swapping in another backend (ports and adapters). The filesystem is the only storage renga has or plans to support. An abstraction with one implementation would only add indirection. Revisit this if renga has to store issues somewhere other than files, such as a remote API.

## Cross-cutting concerns

Four concerns apply across modules: testability, error handling, backward compatibility, and configuration.

### Testability

**Tests use the real filesystem and the real binary; there are no mocks.**

- **What runs for real.** `tests/integration.rs` runs the compiled `renga` binary with `assert_cmd` against a fresh temporary directory per test. Each command gets its working directory explicitly, so tests do not depend on the test runner's current directory.
- **How the code is split.** Functions in `src/domain/` and `src/store/` have unit tests next to them. The domain is tested on strings; store functions that touch files are tested on temporary directories. Command handlers have no unit tests and are covered by the integration tests. Property tests in `src/domain/proptests.rs` check what must hold for any input when issue files are read and edited; they live inside the crate because the functions they call are not public.
- **How rare states are produced.** Tests write the files they need with `fs::write` before running renga: broken frontmatter, a file in the wrong status directory, two files with the same ID. They do not try to reach these states through renga commands.

### Error handling

Errors are `anyhow` errors. Handlers return them to `main`, which prints the whole chain of context as `error: …` and exits with code 1. When adding a fallible step, attach context (usually the file path) with `with_context`.

The exception is commands that take several IDs, such as `done`, `pending`, `in-progress`, and `reopen`. They print each failure in the handler, finish the remaining IDs, and exit with code 1 at the end, so their messages do not reach `main`.

### Backward compatibility

Renga keeps reading every format it has ever written. When a new format replaces an old one, reading code accepts both. Moving all old files to the current format at once is the job of `renga migrate`. Commands that rewrite a single issue, such as `update`, may also move that one issue to its current location. The formats that are still accepted are listed in [spec.md](spec.md).

### Configuration

`.renga.yml` is read once at startup into `Config` and reaches the handlers through `Context`. No other code reads the file; `store::project::issues_dir` takes `issues_dir` from `Config` to locate the issues directory. The keys and their meanings are listed in [spec.md](spec.md).
