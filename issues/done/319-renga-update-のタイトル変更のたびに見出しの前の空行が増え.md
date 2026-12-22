---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_at:0.20.0, since:0.9.0]
created_at: 2026-12-22T23:32:14+09:00
closed_at: 2026-12-22T23:36:29+09:00
---

# renga update のタイトル変更のたびに見出しの前の空行が増える

`renga update <ID> <title>` でタイトルを変えるたびに、frontmatter の閉じる `---` と `# 見出し` の間の空行が1行ずつ増える。

## 再現

```sh
renga create A --body b
renga update 1 B
renga update 1 C   # 閉じる `---` と `# C` の間の空行が3行になる
```

## 原因

`src/commands/update.rs` のタイトルの分岐は、`require_frontmatter` が返す本文（先頭の空行を含む）を見出しの置換にかけ、`---\n{fm}\n---\n\n` の後ろに付け直す。本文の先頭の空行が残ったまま空行を1つ足すので、変更のたびに1行増える。

`--append` のレビューで見つかった（#228）。

