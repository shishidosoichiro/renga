---
type: Issue
schema_version: 1
status: done
priority: medium
area: cli
labels: [found_at:0.20.0]
created_at: 2026-12-22T23:42:06+09:00
closed_at: 2026-12-22T23:49:19+09:00
---

# タイトルと見出しを含む --body を一緒に渡すと、タイトルが黙って捨てられる

`renga update <ID> <title> --body <text>` で、`text` に `# 見出し` 行があると、位置引数のタイトルが黙って捨てられる。

## 再現

```sh
renga update 1 G --body $'# H\n\nzz'   # 成功し、見出しは `# H` になる
```

## 原因

`src/commands/update.rs` の `--body` の分岐は、タイトルの分岐が書いた本文を丸ごと置き換える。`text` に見出しがあれば、それをそのまま使う。

## 方針の案

spec にはこの組み合わせの決まりが無い。エラーにするのを勧める。2つを一緒に渡すのは、どちらかが間違いだからである。

#319 のレビューで見つかった。

