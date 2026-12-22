---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_at:0.20.0]
created_at: 2026-12-22T18:17:51+09:00
closed_at: 2026-12-22T20:16:18+09:00
---

# 閉じる行が無いだけの frontmatter に「no frontmatter」と報告する

## 問題

`split_frontmatter` が `None` を返すと、呼び出し元は `no frontmatter in <path>` と報告する。`None` になるのは、先頭が `---` 行でない場合と、先頭の `---` 行はあるが閉じる `---` 行が無い場合の2つである。後者では frontmatter が書かれているので、「無い」という文は誤解を招く。

#312 で `----` や `--- `（後ろに空白）の行を閉じる行とみなさなくなったため、この文に当たるファイルが増えた。

報告している場所:

- `src/domain/issue.rs`（`Issue::parse` と `frontmatter_status`）
- `src/commands/update.rs`（タイトルと本文の書き換え）

## 直し方（案）

閉じる `---` 行が無い場合は、`frontmatter has no closing `---` line` のように区別して報告する。`edit_frontmatter` はすでにこの文で報告しているので、それにそろえる。
