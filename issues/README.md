# Issues

Open issues and decisions.

Status: `open` = needs action / `in-progress` = being worked on / `pending` = blocked or deferred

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
| [298](open/298-retro-索引を古い-renga-で作り直してしまった.md) | open | medium | retro: 索引を古い renga で作り直してしまった |
| [299](open/299-improve-unverified-premise.md) | open | high | improve: unverified-premise |
| [302](open/302-retro-architecture-md-とは何かを原典で確かめずに-layers-節を書.md) | open | medium | retro: ARCHITECTURE.md とは何かを原典で確かめずに Layers 節を書いた |
| [303](open/303-improve-unread-source.md) | open | high | improve: unread-source |
| [316](open/316-retro-fixed-at-released-version.md) | open | medium | retro: fixed_at に見つけた版（リリース済みの 0.20.0）を付けた |
| [324](open/324-retro-同じ文字列処理のバグを1件ずつ直し続け-設計の問題と.md) | open | medium | retro: 同じ文字列処理のバグを1件ずつ直し続け、設計の問題として捉えなかった |
| [325](open/325-retro-文字列処理のバグを直す前に-堅牢な作りのための既存.md) | open | medium | retro: 文字列処理のバグを直す前に、堅牢な作りのための既存の手法を調べなかった |

---

## cli

| # | status | priority | title |
|---|---|---|---|
| [87](open/87-renga-next-priority-area-issue.md) | open | medium | renga next — priority・area から次に着手すべき issue を返す（AI のトークン節約） |
| [153](open/153-clap-complete-unstable-dynamic.md) | open | low | clap_complete unstable-dynamic が stable になったら __complete と手書きシェルスクリプトを置き換えを検討する |
| [327](open/327-create-id-が-5-や-007-を受け付け-見えない-issue-やゼロ埋めの-id.md) | open | high | create --id が +5 や 007 を受け付け、見えない issue やゼロ埋めの ID を作る |

---

## config

| # | status | priority | title |
|---|---|---|---|
| [328](open/328-renga-yml-の-issues-dir-を行単位で読み-コメントや入れ子のキー.md) | open | high | .renga.yml の issues_dir を行単位で読み、コメントや入れ子のキーを誤読する |

---

## core

| # | status | priority | title |
|---|---|---|---|
| [89](open/89-renga-done-ai-issue.md) | open | medium | renga done 実行時に AI の作業ログを issue ファイルに構造化して記録する |
| [194](open/194-bulk-update-command.md) | open | medium | area や assignee を条件にした一括更新コマンドがない |
| [203](open/203-git-worktree-issues.md) | open | medium | git worktree 使用時に issues ディレクトリが分離される |
| [256](open/256-core-no-bulk-path-repairs-the-area-layout-that-renga-itself-created.md) | open | medium | core: no bulk path repairs the area layout that renga itself created |
| [276](open/276-area-milestone-assignee-に改行を含む値を受け付けるか決める.md) | open | low | area・milestone・assignee に改行を含む値を受け付けるか決める |
| [292](pending/292-walkdir-を-3-x-に上げる.md) | pending | medium | walkdir を 3.x に上げる |
| [323](open/323-create-と-update-で本文の-見出しの扱いが違う.md) | open | medium | create と update で本文の # 見出しの扱いが違う |
| [326](open/326-大文字小文字を区別しないファイルシステムで-update-が-issue.md) | open | high | 大文字小文字を区別しないファイルシステムで、update が issue ファイルを消す |
| [329](open/329-状態の遷移は-frontmatter-を編集-解析できないときにファイル.md) | open | high | 状態の遷移は、frontmatter を編集・解析できないときにファイルを動かさずエラーにする |
| [330](open/330-issue-ファイルの読み書きを-入口で1回だけ解析する設計に作.md) | open | high | issue ファイルの読み書きを、入口で1回だけ解析する設計に作り直す |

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

## test

| # | status | priority | title |
|---|---|---|---|
| [321](open/321-ファイルを書き換えるコマンドのテストを-ファイル全体を.md) | open | medium | ファイルを書き換えるコマンドのテストを、ファイル全体を比べる形にする |

---

