---
type: Issue
schema_version: 1
status: done
priority: low
area: core
labels: []
created_at: 2026-12-21T11:11:54+09:00
closed_at: 2026-12-21T16:11:43+09:00
---

# all_issues は失敗しないのに Result を返している


## 問題

`all_issues`（`src/store/find.rs`）の中には `?` も `Err` を返す箇所もなく、実際には失敗しない（2026-12-21 時点。#287 のレビューで見つけた）。それでも `Result<Listing>` を返すので、呼び出し元は起こらないエラーを扱っている。

- `src/commands/completions.rs` の `Err(_) => Vec::new()` は通らない分岐で、カバレッジを下げている
- `list`・`write_readme` の `?` も意味を持たない

## 進め方（案）

- 失敗しないことを確かめたうえで、戻り値を `Listing` にする
- 将来、失敗する処理を足すときに戻すことになるので、その見込みが無いかを先に確かめる
