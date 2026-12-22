---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
closed_at: 2026-12-22T12:37:45+09:00
---

# issue 作成時に重複 ID を防止できない

## 問題

同じ ID のファイルが複数存在しても `renga create` 時に弾かれない。
今回 #188 が2ファイル存在していることが `renga validate` で判明した。

## 期待する動作

`renga create` 時に既存 ID と衝突しないことを確認する。
または `renga validate` を常時走らせて重複を即座に検出できる仕組みを提供する。

## 結論（2026-12-22）

1つのチェックアウトの中で `renga create` が重複 ID を作る経路は塞がっているので、解決済みとして close する。

- 自動採番の `next_id` は、`done/`・エリアのディレクトリ・ディレクトリ型 issue を含む全ファイルの最大の ID に1を足す。読めないエントリがあれば失敗する
- `--id` は `find_issue_files` で既存の ID を探し、あれば `issue N already exists` で止まる。done の issue・ディレクトリ型 issue・ゼロ埋め ID との衝突はテストがある
- ファイルは `create_new` で作るので、既存のファイルを上書きしない

#188 の2つ目のファイルは一度もコミットされていないので、どこから来たかは履歴から分からない。

次の2つの経路は残る。どちらも `renga validate` が重複を報告し、`done`・`update` などは重複した ID を拒む（#307）。

- 2つのプロセスが同時に `renga create` すると、同じ最大値を読んで同じ ID を採番しうる
- 別のブランチや worktree で起票してマージすると重複する（#203）
