# Changelog

All notable changes to this project will be documented in this file.
## [0.20.0] - 2026-12-22

### 🐛 Bug Fixes

- [`475a6aa`] Keep in-progress issues in the issues/README.md index
- [`a9accba`] [`fd530c5`] Report a missing status in validate only when the frontmatter has no top-level status value
  - validate reads the frontmatter as YAML, so `status : done` and `"status": done` count, and a `status:` nested under another key does not. An empty `status:` is reported as `missing status`, also under open/, and `--auto-correct` no longer moves such an issue from done/ to open/.
- [`6275f9d`] [`8ad09e4`] Refuse to act on an issue ID that more than one file uses
  - `done`, `pending`, `in-progress`, `reopen`, `update`, `edit`, and `show` used to act on whichever file came first by name; `done` could overwrite a done copy with the open one. They now fail and name the files.
- [`fbe07f2`] Report unreadable directories under issues/ instead of skipping the issues inside
- [`b5789a9`] Report an unreadable issue file in validate and keep checking the rest

### 🚜 Refactor

- [`7bf9211`] [**breaking**] Stop exposing renga's internals as a library API
  - The renga library now exposes only renga::run(). The modules cli, commands, config, issue, project and readme, and the Context and FbimError types, are no longer public. Tools that read issues should run `renga list --json` or `renga show --json` instead.
- [`8660482`] Split the issue module into domain and store layers
- [`df08fad`] Print warnings only from command handlers
- [`4b4371a`] Share one implementation among done, pending, in-progress, and reopen
- [`b818747`] Let commands touch the filesystem only through the store
- [`120c8ed`] Stop wrapping the issue listing in a Result that is never an error
- [`e16e51a`] Read YAML with the maintained serde-saphyr instead of the deprecated serde_yaml
  - Existing issues and `.renga.yml` read the same. YAML errors now give a line and column instead of a key path. A tagged scalar such as `!!int` on a string field, and input beyond the parser's limits (nesting deeper than 64 levels, runaway alias expansion), are now errors.
- [`c484627`] Drop the first-match issue lookup in favor of find_issue_files
## [0.19.0] - 2026-12-18

### 🚀 Features

- [`1c7711f`] Record when issues are created, started, and closed
## [0.18.0] - 2026-10-09

### 🚀 Features

- [`1132516`] Add OKF type key to issue frontmatter
- [`4cce4a1`] Filter list by several labels, label prefixes, and excluded labels
- [`5dfd1b7`] Add --count to list for scripts and gates
- [`58560c3`] Add default labels for create in .renga.yml

### 🐛 Bug Fixes

- [`f1ed92c`] Quote labels that would break the frontmatter YAML
- [`af2a39a`] [**breaking**] Edit frontmatter as YAML so block-style values can be updated
  - The library functions in `renga::issue`, `set_frontmatter_field` and `remove_frontmatter_field`, now return the type `anyhow::Result<String>` instead of `String`. Callers should propagate the error with `?` (or handle it) where they previously used the string.
- [`755b003`] Pick the same file on every platform when issues share an ID
## [0.17.0] - 2026-07-27

### 🚀 Features

- [`6fe52d7`] *(core)* Nest issues under an area directory via group_by
- [`edf7865`] *(core)* Add defaults.dir config and apply it in migrate

### 🐛 Bug Fixes

- [`9ac3d7d`] Stop offering malformed filenames as completion candidates
- [`b95c8a4`] Keep attachments inside a directory-based issue from being read as issues
- [`052da22`] Offer directory-based issues as shell completion candidates
- [`33f6113`] Stop offering open issues as `renga reopen` completion candidates
- [`1eff237`] Stop a custom issues_dir name from reserving an issue ID

### 🚜 Refactor

- [`563e482`] *(core)* Consolidate issue relocation into a shared helper
## [0.16.0] - 2026-07-02

### 🚀 Features

- [`8df5b9f`] Allow update/edit to modify done issues without reopening

### 🐛 Bug Fixes

- [`3a67de1`] Truncate slugs by byte length instead of character count
## [0.15.0] - 2026-06-29

### 🚀 Features

- [`3450c3e`] Support directory layout for issues (--dir=true|false)

### 🐛 Bug Fixes

- [`876fa39`] Preserve Unicode characters in auto-generated slugs
## [0.14.0] - 2026-06-22

### 🚀 Features

- [`1be2289`] *(cli)* Validate selected issues and auto-correct status dirs

### 🐛 Bug Fixes

- [`84b37e9`] *(cli)* Operate on misplaced active issues
- [`2abf200`] *(cli)* Require explicit active status for misplaced issues
## [0.13.0] - 2026-06-12

### Features

- *(core)* Add `assignee` field to issue front matter
- *(core)* Clear `milestone` and `assignee` by passing an empty string

### Bug Fixes

- *(docs)* Add missing `--milestone` to skill argument-hints

## [0.12.0] - 2026-06-10

### Features

- *(cli)* Accept JSON input for `create` and `update` commands

### Bug Fixes

- *(cli)* Add missing `milestone` field on `update`
- *(core)* Generate README links relative to the issues directory

## [0.11.0] - 2026-06-06

### Features

- *(cli)* Accept multiple IDs for `done`, `pending`, `in-progress`, and `reopen`

### Bug Fixes

- *(cli)* Add descriptions to `--status` values and shell name candidates in completions

## [0.10.0] - 2026-06-05

### Features

- *(cli)* Add descriptions to completion candidates for `--priority` and `--status`

## [0.9.1] - 2026-06-05

### Bug Fixes

- *(cli)* Add `--add-label`, `--remove-label` to `update` completion and `--milestone` to `list` completion

## [0.9.0] - 2026-06-05

### Features

- *(cli)* `renga update`: add `--title`, `--add-label`/`--remove-label` flags; protect body from accidental truncation
- *(core)* **Breaking:** Reorganize issues into per-status subdirectories (`issues/open/`, `issues/done/`, etc.)

  **Migration:** Run `renga migrate` to move existing issue files into the new layout.

## [0.8.0] - 2026-06-03

### Features

- *(core)* Add `in-progress` status
- *(cli)* Add `renga info` command

## [0.7.0] - 2026-05-31

### Features

- *(cli)* Add `--label` to `create` and `--json` to `show`

## [0.6.0] - 2026-05-29

### Features

- *(cli)* Add `renga edit` and `renga update` commands

## [0.5.1] - 2026-05-29

### Features

- Publish to crates.io — install with `cargo install renga`

## [0.5.0] - 2026-05-29

### Features

- **Breaking:** Rename tool from `fbim` to `renga`; update all command names accordingly

  **Migration:** Replace `fbim` with `renga` in scripts and shell configurations. The `.fbim.yml` config file is now `.renga.yml`.

- *(cli)* Add `--body -` to read issue body from stdin
- *(cli)* Add `--id` to specify an issue number explicitly on `create`
- *(core)* Add `schema_version` field to issue front matter
- *(cli)* Add `validate` command to check issue file integrity
- Support installation via `npx skills add`

### Bug Fixes

- *(core)* Fix `set_frontmatter_field` incorrectly re-parsing front matter when body contained `---`
- *(core)* Improve file operation safety for `reopen`, `done`, and `create`
- *(config)* Propagate `.renga.yml` YAML parse errors instead of silently ignoring them
- *(core,cli)* Remove trailing dash from slugs; default `--area` to empty string
- *(cli)* Reject invalid `--status` values with an error; fix completions and help text
- *(core)* Fall back to filename stem when issue title cannot be extracted
- *(core)* Validate that `--id 0` and non-numeric IDs are rejected
- *(core)* Fix `reopen` overwriting an already-open issue

## [0.4.0] - 2026-05-26

### Features

- *(core)* Add `milestone` field to issue front matter

## [0.3.0] - 2026-05-26

### Features

- *(core)* Assign `unknown` status to files without front matter
- *(core)* Search `issues/` recursively; add `Priority::Unknown` variant

### Bug Fixes

- *(core)* Skip unparseable issue files with a warning instead of aborting
- *(core)* Show Markdown files without front matter using default field values

## [0.2.1] - 2026-05-26

### Bug Fixes

- *(cli)* Show `--version` and `--help` in tab completion for `renga --`
- *(cli)* Fix issue list sort order to be numeric

## [0.2.0] - 2026-05-25

### Features

- *(core)* Use plain integer IDs instead of zero-padded IDs (e.g. `42` instead of `00042`)

## [0.1.0] - 2026-05-25

Initial release. Rust rewrite of the original Python/bash implementation.

### Features

- `renga init` — initialize a new issues directory
- Shell completions for bash and zsh (including issue title display)
- Individual skills: `renga-create`, `renga-done`, `renga-pending`, `renga-reopen`, `renga-list`, `renga-show`
- Parent directory search for issues directory; `issues_dir` config support
- Binary distribution via package registry

### Bug Fixes

- Fix broken-pipe panic in `completions`
- Fix CI coverage collection on Kubernetes
