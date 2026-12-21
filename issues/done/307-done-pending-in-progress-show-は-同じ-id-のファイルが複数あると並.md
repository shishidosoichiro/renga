---
type: Issue
schema_version: 1
status: done
priority: low
area: core
labels: [bug, found_at:0.19.0, fixed_at:0.20.0]
created_at: 2026-12-21T22:48:09+09:00
closed_at: 2026-12-21T23:17:45+09:00
---

# done・pending・in-progress・show は、同じ ID のファイルが複数あると並び順で片方を選ぶ

## 現象

`done`・`pending`・`in-progress` は `find_active_issue` を使い、その中の `find_issue(…, false)` が、ファイル名の順で最初に見つけたファイルを返す（`src/store/find.rs`）。`show` と `create --id` も `find_issue` を使う。

area のディレクトリをまたいで、同じ ID の active なファイルが2つあると、並び順で片方だけを操作する。どちらを操作したかは利用者に知らされない。#285 のレビューで指摘された（2026-12-21）。

#285 では `reopen` だけを直した。同じ ID のファイルを `find_issue_files` で全部集め、2件以上ならどれも動かさずエラーにする。

## 対応案

- 状態を変えるコマンド（`done`・`pending`・`in-progress`）も、`reopen` と同じく、同じ ID のファイルが複数あればエラーにする
- `show` は読むだけなので、警告を出して1つを表示するか、エラーにするかを決める
- `create --id` は既にあるかを調べるだけなので、今のままでよい
