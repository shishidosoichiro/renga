---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
created_at: 2026-12-22T12:42:53+09:00
closed_at: 2026-12-22T15:25:05+09:00
---

# edit_frontmatter の区切りの探し方を split_frontmatter にそろえる


## 問題

frontmatter の区切り（先頭の `---` 行と、閉じる `---` 行）の探し方が2か所に書かれている。

- `split_frontmatter`（`src/domain/frontmatter.rs`）: 読み込み・`update` のタイトルと本文の書き換えが使う
- `edit_frontmatter`（同じファイル）: frontmatter の編集が使う。`split_frontmatter` を呼ばず、同じ規則を自前で書いている

いまは規則が同じだが、片方だけを直すと、ある経路では読めて別の経路では編集できない issue ができる（#289 で扱ったずれと同じ種類）。

## 直し方（案）

`edit_frontmatter` も `split_frontmatter` で frontmatter と本文を分ける。閉じる `---` 行を書き戻す処理は `edit_frontmatter` に残す。挙動は変えない（`refactor:`）。
