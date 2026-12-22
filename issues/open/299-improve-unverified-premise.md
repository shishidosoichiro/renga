---
type: Issue
schema_version: 1
status: open
priority: high
area: agent
labels: [improve, unverified-premise]
created_at: 2026-12-21T00:43:49+09:00
---

# improve: unverified-premise

同じ型（unverified-premise）の open な retro が2件になった。

- #279: self-improve が、セッション開始時に読み込まれた古い CLAUDE.md を見て、すでに直っている指示を古いと判断した
- #298: src で索引の作り方を変えたあと、PATH の renga（リリース版）で `renga done` を実行し、索引を古いコードで作り直した
- #316: v0.20.0 のリリース後に直したバグに、リリース前と同じ `fixed_at:0.20.0` を付けた。最新のタグと次の版が同じだと確かめずに使った

どちらも、いま動いているもの（読み込まれた指示、PATH のバイナリ）が手元の最新の状態と同じだと確かめずに使った。宍戸さんの承認後に self-improve に渡す。
