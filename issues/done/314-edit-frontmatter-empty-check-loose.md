---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_in_impl]
created_at: 2026-12-22T18:17:51+09:00
closed_at: 2026-12-22T19:52:35+09:00
---

# edit_frontmatter の空の判定が ---- で始まる frontmatter も「キーが無い」とみなす

## 問題

`edit_frontmatter`（`src/domain/frontmatter.rs`）は、先頭の `---\n` の直後が `---` で始まると `frontmatter has no keys to edit` で止まる。この判定は、閉じる行を `---` で始まる行とみなしていた頃の名残である。#312 で閉じる行は `---` だけの行に限ったので、`---\n----\n...` のように frontmatter の最初の行が `----` のファイルも「キーが無い」と報告してしまう。

0.20.0 では `----` も閉じる行だったので、この判定は正しかった。ずれは #312 の修正（43e9ae9、未リリース）で生じた。

どのみち YAML として不正なので編集はエラーになり、ファイルも変わらない。違うのはエラー文だけである。

## 直し方（案）

`split_frontmatter` と同じ規則で、空の frontmatter（`---\n---\n` や `---\n---`）だけを「キーが無い」と判定する。
