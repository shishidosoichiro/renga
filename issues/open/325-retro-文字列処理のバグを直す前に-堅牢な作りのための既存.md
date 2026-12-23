---
type: Issue
schema_version: 1
status: open
priority: medium
area: agent
labels: [retro, unread-source]
created_at: 2026-12-23T15:05:09+09:00
---

# retro: 文字列処理のバグを直す前に、堅牢な作りのための既存の手法を調べなかった

## 観測

#312〜#322 の修正と、#322 での CommonMark のフェンスの判定の手書きを、既存の手法やライブラリを調べずに進めた。AGENTS.md の「ベストプラクティスを先に調べる」に当たる調査は、#315 の空の frontmatter（ferromark のテスト）と #228 の追記の区切り（git notes）だけだった。宍戸さんが「堅牢にするノウハウを参考にしているか」と指摘した。

## そのとき何が見えていたか

各修正の前に読んでいたのは、issue の再現手順と触る関数、CommonMark の仕様の該当節だった。「Parse, don't validate」・property-based testing・Markdown のパーサーのクレート（pulldown-cmark）は、調べていなかった。YAML の側はすでに yaml-edit で書式を保って編集しているのに、Markdown の側を同じ考え方で扱えないかは考えなかった。

## 推測

調べる対象を「このバグの正しい振る舞い」に限り、「この種類の処理を堅牢に書く方法」を調べる対象にしていなかった。#324 と同じく、作業の単位が issue 1件に閉じていた。

