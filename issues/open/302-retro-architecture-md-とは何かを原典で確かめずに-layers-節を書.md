---
type: Issue
schema_version: 1
status: open
priority: medium
area: agent
labels: [retro, unread-source]
created_at: 2026-12-21T09:17:26+09:00
---

# retro: ARCHITECTURE.md とは何かを原典で確かめずに Layers 節を書いた


## 観測

#290 で ARCHITECTURE.md に Layers 節を足してコミットした（1df8ed6）。宍戸さんに「ARCHITECTURE.md はどういうものなのかはネットで調べたりはしてある？」と聞かれた。調べたのは検索1回で、ARCHITECTURE.md を提唱した記事（matklad "ARCHITECTURE.md", 2021）の本文は読んでいなかった。

聞かれてから本文を読んだ。記事は「頻繁に変わらないことだけを書く」「コードと同期させようとしない」としている。書いた Layers 節には、移行中の今の状態を述べる文が入っていた（"Both are defined in `src/lib.rs` today"、"Some of today's code predates these rules ..."）。

## そのとき何が見えていたか

- 読んでいたもの: 既存の ARCHITECTURE.md の冒頭（"It only covers things that rarely change"）、#290 の本文と出典（Rust Book 12.3、Functional Core, Imperative Shell）、検索結果の要約（rust-analyzer の architecture.md と、matklad の記事の抜粋）
- 読んでいなかったもの: matklad の記事の本文。rust-analyzer の architecture.md の本文
- AGENTS.md の「ベストプラクティスを先に調べる」は読んでいた。検索を1回したことで、調べたつもりになっていた

## 推測

- 調べる対象を「層の分け方」に絞り、「その内容を書く文書の形式」は既にある ARCHITECTURE.md に従えばよいと考えた。そのため、文書の形式についての原典を読む必要に気づかなかった
- 検索結果の要約に記事の要点が出ていたので、本文を読んだのと同じだと扱った
