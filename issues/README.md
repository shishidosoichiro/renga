# Issues

Open issues and decisions.

Status: `open` = needs action / `pending` = blocked or deferred

Closed issues are moved to `done/`.

---

## agent

| # | status | priority | title |
|---|---|---|---|
| [172](open/172-codex-agents.md) | open | medium | Codex/.agents 向けの公開ドキュメントと開発規約を整合させる |
| [173](open/173-retro-unwrap.md) | open | medium | retro: 全体レビューで unwrap 観点の確認結果を報告し漏らした |
| [181](open/181-retro.md) | open | medium | retro: できるかどうかの質問に確認実行で返した |
| [197](open/197-retro-status-authoritative-sou.md) | open | medium | retro: status authoritative source の既存判断を確認せず推奨した |
| [201](open/201-codex-agents-agents-md.md) | open | medium | .codex/ .agents/ にサブエージェントが未定義 — AGENTS.md が参照しているが実体がない |
| [279](open/279-retro-self-improve-がセッション開始時の古い-claude-md-を見て-直.md) | open | medium | retro: self-improve がセッション開始時の古い CLAUDE.md を見て、直っている指示を古いと判断した |
| [283](open/283-codex-用の-custom-agent-定義を-codex-agents-に置き-claude-agents-の定.md) | open | medium | Codex 用の custom agent 定義を .codex/agents/ に置き、.claude/agents/ の定義を参照させる |

---

## ci

| # | status | priority | title |
|---|---|---|---|
| [260](open/260-ci-release-workflow-s-macos-13-build-job-never-starts-and-times-out-after-24h.md) | open | medium | ci: release workflow's macos-13 build job never starts and times out after 24h |
| [278](open/278-ci-の-clippy-を-all-targets-で実行する.md) | open | medium | CI の clippy を --all-targets で実行する |
| [294](open/294-rust-のツールチェーンの版を-rust-toolchain-toml-にだけ書く.md) | open | medium | Rust のツールチェーンの版を rust-toolchain.toml にだけ書く |

---

## cli

| # | status | priority | title |
|---|---|---|---|
| [87](open/87-renga-next-priority-area-issue.md) | open | medium | renga next — priority・area から次に着手すべき issue を返す（AI のトークン節約） |
| [153](open/153-clap-complete-unstable-dynamic.md) | open | low | clap_complete unstable-dynamic が stable になったら __complete と手書きシェルスクリプトを置き換えを検討する |
| [167](open/167-split-complete-update-test.md) | open | low | complete_update_shows_open_issues_and_flags を2つのテストに分割する |
| [228](open/228-feat-add-append-to-renga-update-for-appending-text-to-issue-body.md) | open | medium | feat: add --append to renga update for appending text to issue body |

---

## core

| # | status | priority | title |
|---|---|---|---|
| [89](open/89-renga-done-ai-issue.md) | open | medium | renga done 実行時に AI の作業ログを issue ファイルに構造化して記録する |
| [194](open/194-bulk-update-command.md) | open | medium | area や assignee を条件にした一括更新コマンドがない |
| [195](open/195-prevent-duplicate-ids.md) | open | medium | issue 作成時に重複 ID を防止できない |
| [203](open/203-git-worktree-issues.md) | open | medium | git worktree 使用時に issues ディレクトリが分離される |
| [256](open/256-core-no-bulk-path-repairs-the-area-layout-that-renga-itself-created.md) | open | medium | core: no bulk path repairs the area layout that renga itself created |
| [274](open/274-serde-yaml-deprecated-から読み込みを移行する.md) | open | medium | serde_yaml（deprecated）から読み込みを移行する |
| [275](open/275-validate-が-status-キーを行頭の文字列で探しており-yaml-として.md) | open | low | validate が status キーを行頭の文字列で探しており、YAML として判定していない |
| [276](open/276-area-milestone-assignee-に改行を含む値を受け付けるか決める.md) | open | low | area・milestone・assignee に改行を含む値を受け付けるか決める |
| [285](open/285-reopen-が-done-の-issue-を探すとき-アルファベット順に頼らな.md) | open | low | reopen が done の issue を探すとき、アルファベット順に頼らない |
| [286](open/286-ライブラリとして公開する範囲を絞り-内部の変更が破壊的.md) | open | high | ライブラリとして公開する範囲を絞り、内部の変更が破壊的変更にならないようにする |
| [287](open/287-src-issue-rs-を役割ごとのモジュールに分ける.md) | open | medium | src/issue.rs を役割ごとのモジュールに分ける |
| [288](open/288-done-pending-in-progress-の重複したコマンド実装を共通化する.md) | open | medium | done・pending・in-progress の重複したコマンド実装を共通化する |
| [289](open/289-frontmatter-の読み書きを-yaml-の構文木にそろえる.md) | open | medium | frontmatter の読み書きを YAML の構文木にそろえる |
| [290](open/290-内部構成を層に分け-依存の向きを-architecture-md-で定める.md) | open | high | 内部構成を層に分け、依存の向きを ARCHITECTURE.md で定める |
| [292](pending/292-walkdir-を-3-x-に上げる.md) | pending | medium | walkdir を 3.x に上げる |
| [295](open/295-issues-readme-md-に-in-progress-の-issue-を載せるか決める.md) | open | medium | issues/README.md に in-progress の issue を載せるか決める |

---

## docs

| # | status | priority | title |
|---|---|---|---|
| [12](pending/12-changelog-md-unreleased-keep-a.md) | pending | low | CHANGELOG.md の [Unreleased] セクションと空行が抜けている（Keep a Changelog 形式） |
| [14](pending/14-changelog-keep-a-changelog.md) | pending | medium | CHANGELOG を Keep a Changelog 形式に移行するか検討する |
| [102](pending/102-code-of-conduct-md.md) | pending | medium | CODE_OF_CONDUCT.md を追加する |
| [103](pending/103-security-md.md) | pending | medium | SECURITY.md を追加する |

---

## misc

| # | status | priority | title |
|---|---|---|---|
| [58](open/58-zenn-reddit.md) | open | medium | メディア活動: Zenn / Reddit への投稿 |
| [84](open/84-mcp-renga-mcp-server.md) | open | low | MCP サーバーモード（renga mcp-server）の追加を検討する |

---

