---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_at:0.20.0]
created_at: 2026-12-22T20:16:46+09:00
closed_at: 2026-12-22T20:40:11+09:00
---

# CRLF の frontmatter を読むと「no frontmatter」と報告する

## 問題

行末が CRLF のファイル（`---\r\n...`）は frontmatter を持っているのに、読み込みの経路（`require_frontmatter`、#313）は `no frontmatter in <path>` と報告する。同じファイルでも、`done` などの編集の経路は `frontmatter with CRLF line endings cannot be edited` と報告するので、コマンドによって文が食い違う。

`renga update <ID> --priority high` で `no frontmatter` と出ることは、#313 のレビューで確かめた。

## 直し方（案）

`require_frontmatter` で `---\r\n` から始まる場合を区別し、CRLF であることを報告する。CRLF のファイルを読めるようにするかは、別に決める。
