# Renga — File-Based Issue Management

[![CI](https://github.com/shishidosoichiro/renga/actions/workflows/ci.yml/badge.svg)](https://github.com/shishidosoichiro/renga/actions/workflows/ci.yml)
[![Coverage](https://codecov.io/gh/shishidosoichiro/renga/branch/main/graph/badge.svg)](https://codecov.io/gh/shishidosoichiro/renga)
[![Crates.io](https://img.shields.io/crates/v/renga.svg)](https://crates.io/crates/renga)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

renga は issue をファイルで管理する CLI ツールです。普通の Markdown なので、エディタ・grep・git・AI エージェントがそのまま読み書きできます。`renga create "タイトル"` で issue を作成し、`renga done 1` で閉じます。

> English version: [README.md](README.md)

## クイックスタート

```sh
# 1. インストール
bash <(curl -fsSL https://raw.githubusercontent.com/shishidosoichiro/renga/main/install.sh)

# 2. 初期化（git リポジトリがなくても動く）
renga init

# 3. 最初の issue を作る
renga create "最初のタスク"
```

以上。`issues/` ディレクトリにファイルが作られる。

## AI エージェントとの推奨ワークフロー

```text
1. タスクの issue を作る
   renga create "入力バリデーションを追加する" --area core

2. エージェントが作業前に renga list で確認する

3. 作業中に判断・制約を issue 本文の ## Notes に追記する

4. 実装後に renga validate を実行する

5. 修正コミットと一緒に issue を close する
   renga done 1
   git add issues/ src/
   git commit -m "feat: 入力バリデーションを追加 (#1)"
```

issue ファイルとコードの変更が同じコミットに入る——git の履歴が全体像を語る。

## Claude Code integration

Claude が作業しながら issue を作り、完了したら close する——コーディングのフローを止めずに issue 管理が回る。

スキルをインストールすれば、Claude Code の中で `/renga` を使って issue を管理できる。

```sh
# Node.js がある場合
npx skills add shishidosoichiro/renga

# Node.js がない場合
mkdir -p ~/.claude/skills/renga
curl -fsSL https://raw.githubusercontent.com/shishidosoichiro/renga/main/skills/renga/SKILL.md \
  -o ~/.claude/skills/renga/SKILL.md
```

あとは Claude Code セッションの中で直接使うだけ。

```
/renga create "入力バリデーションを追加する"
/renga list
/renga update 3 --add-label bug
/renga done 3
```

| コマンド | 動作 |
|---|---|
| `/renga [create] <タイトル>` | issue を作成する |
| `/renga done <ID>...` | 完了にする |
| `/renga pending <ID>...` | 保留にする |
| `/renga in-progress <ID>...` | 作業中にする |
| `/renga reopen <ID>...` | 再開する |
| `/renga update <ID> ...` | issue のフィールドを更新する |
| `/renga list` | open・in-progress・pending の一覧を表示する |
| `/renga show <ID>` | 詳細を表示する |

## GitHub Issues を使う前に

**ソロ開発者・小規模チーム**で、外部サービスのセットアップなしにすぐ作業を始めたい人向け。

- Claude Code などの AI ツールを使っていて、ターミナルを離れずに issue 管理をしたい
- GitHub Issues を設定する前のプロジェクトで使いたい
- ネットワークのない環境やプライベートなマシンで開発している
- issue の変更履歴をコードと同じ git に残したい

コメント・担当者・通知・Web UI が必要なら、GitHub Issues や Linear を使うほうがいい。Renga は意図的にシンプルに絞っている。

## 何が違うのか

- **AI ネイティブ**: issue ファイルは普通の Markdown なので、LLM がそのまま読み書きできる。エージェントが issue を開き、修正して、close する——一つのセッションで完結する。
- **オフラインで動く**: ネットワーク接続もアカウントも API トークンも不要。`renga init` だけで始められる。
- **設定不要**: どのディレクトリにも置くだけで使える。プロジェクト設定も外部サービスも要らない。
- **コードと一緒に暮らす**: issue ファイルはただのファイル。好きなエディタで開けて、grep で検索できて、修正コードと一緒に git にコミットできる。
- **データは手元に**: エクスポートは要らない。renga を使い続けても使わなくなっても、ファイルはそのまま読める。

## インストール

インストールスクリプトがプラットフォームに合ったバイナリを GitHub Releases から取得してインストールする。

```sh
bash <(curl -fsSL https://raw.githubusercontent.com/shishidosoichiro/renga/main/install.sh)
```

ソースからビルドする場合:

```sh
cargo install renga
```

## コマンド

| コマンド | 動作 |
|---|---|
| `renga init` | issues ディレクトリを初期化する |
| `renga create <タイトル> [--id <N>] [--slug <slug>] [--priority high\|medium\|low] [--area <area>] [--body <テキスト\|-\>] [--milestone <milestone>] [--assignee <assignee>] [--label <label>]... [--no-default-labels] [--dir=true\|false]` | issue を作成する（`--body -` で標準入力から本文を読む。`--dir=true` でディレクトリ形式） |
| `renga create --json` | 標準入力の JSON object から issue を作成する |
| `renga done <ID>...` | issue を完了にする |
| `renga pending <ID>...` | issue を保留にする |
| `renga in-progress <ID>...` | issue を作業中にする |
| `renga reopen <ID>...` | issue を再開する |
| `renga list [--status open\|pending\|in-progress\|done\|unknown] [--area <area>] [--label <label>]... [--not-label <label>]... [--milestone <milestone>] [--assignee <assignee>] [--json \| --count]` | issue 一覧を表示する（`--label` の繰り返しは AND、末尾の `*` は前方一致、`--count` は件数だけを出す） |
| `renga show <ID> [--json]` | issue の詳細を表示する |
| `renga edit <ID>` | `$EDITOR` で issue を開く（人間向け） |
| `renga update <ID> [<タイトル>] [--priority ...] [--area ...] [--status ...] [--milestone ...] [--assignee ...] [--label ...]... [--add-label ...]... [--remove-label ...]... [--body <テキスト\|->] [--append <テキスト\|->]` | issue のフィールドを更新する（AI・スクリプト向け） |
| `renga update <ID> --dir=true\|false` | issue をフラットファイルとディレクトリ形式の間で変換する |
| `renga update <ID> --json` | 標準入力の JSON object から issue のフィールドを更新する |
| `renga info` | プロジェクトルート・issues ディレクトリ・設定ファイルの場所と現在の設定を表示する |
| `renga migrate` | イシューを現在のレイアウトに移行し（ステータス別ディレクトリ、設定があれば `group_by`・`defaults.dir` も）、frontmatter に `type: Issue` がなければ追加する |
| `renga validate [ID]... [--auto-correct]` | issue のスキーマ・status エラー、ID 重複、status ディレクトリ不整合を検出する |
| `renga completions bash\|zsh\|fish` | シェル補完スクリプトを表示する |
| `renga help [コマンド]` | ヘルプを表示する |

`--milestone` または `--assignee` に空文字列を渡すとフィールドを削除できる: `renga update 1 --assignee ''`

frontmatter の `status` を正とする情報源とする。active issue が誤って
`done/` 配下にある場合、active issue 用コマンドはその issue を操作し、warning と
`renga validate <ID> --auto-correct` の推奨を表示する。通常の `status: done`
issue は、status を変更するコマンド（`done`・`pending`・`in-progress`・
`reopen`）については reopen するまで実行できない。ただし `update` と `edit` は
reopen せずに done issue のフィールド（label・assignee・milestone・本文・
タイトル）を編集できる。

```sh
# JSON 出力を jq にパイプする
renga list --json | jq '.[] | select(.area == "auth")'

# 完了した issue の作成・着手・完了の日時（不明なら null）
renga list --status done --json | jq '.[] | {id, created_at, started_at, closed_at}'

# JSON 入力はスクリプトや AI エージェントで使いやすい
printf '%s\n' '{"title":"Bug","area":"cli","labels":["bug"],"body":"details"}' | renga create --json
printf '%s\n' '{"priority":"high","add_labels":["urgent"]}' | renga update 1 --json
```

## renga が issues/ を探す仕組み

`renga` コマンドを実行すると、カレントディレクトリからファイルシステムのルートに向かって上位を辿り、最初に次のいずれかに該当するディレクトリで止まる。

1. `.renga.yml` が存在する — そのファイルの `issues_dir` の値を issues ディレクトリとして使う（デフォルト: `issues`）
2. `issues/` サブディレクトリが存在する

サブディレクトリのどこから実行しても、上位の issues ディレクトリを自動的に見つける。何も見つからない場合は、カレントディレクトリの `issues/` にフォールバックする。

## シェル補完

サブコマンド・フラグ・イシュー番号のタブ補完を有効にする。

**bash** — `~/.bashrc` に追加:

```sh
eval "$(renga completions bash)"
```

**zsh** — `~/.zshrc` に追加:

```sh
source <(renga completions zsh)
```

**fish** — 一度だけ実行:

```sh
renga completions fish > ~/.config/fish/completions/renga.fish
```

## カスタマイズ

プロジェクトルートに `.renga.yml` を置く。

```yaml
issues_dir: issues    # デフォルト: issues

area_order:           # 一覧での area の表示順（省略時はアルファベット順）
  - backend
  - frontend
  - infra
  - misc

area_labels:          # area の表示名
  backend: "バックエンド"
  frontend: "フロントエンド"
  infra: "インフラ"
  misc: "その他"

group_by:             # issue を area ディレクトリ配下にネストする（issues/<area>/<status>/...）
  - area

defaults:             # create に適用する既定値
  dir: false          # create --dir のデフォルト
  labels: [inbox]     # 新しい issue すべてに付けるラベル（--no-default-labels で外す）
```

`group_by: [area]` を設定すると status の上に area のディレクトリ階層が加わり、1つのプロジェクトの area で作業する際にファイルシステム上で他 area のファイルと混ざらなくなる。`defaults.dir: true` にすると `create` はデフォルトで dir-based issue を作成する（issue に添付ファイルをよく置く運用で便利）。詳細（既存 issue を `renga migrate` で移行する方法を含む）は [spec.ja.md](spec.ja.md) を参照。

## 開発

```sh
cargo test            # テスト実行
cargo test --doc      # doctest 実行
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo doc --no-deps --open
```

ファイル形式と命名規則の仕様は [spec.ja.md](spec.ja.md) を参照。
