---
type: Issue
schema_version: 1
status: open
priority: medium
area: agent
labels: [retro, unverified-premise]
created_at: 2026-12-21T00:43:34+09:00
---

# retro: 索引を古い renga で作り直してしまった

## 観測

2026-12-21、#295（in-progress の issue を issues/README.md の索引に載せる）を src で直したあと、`renga done 295` を PATH の renga（リリース済みの 0.19.0）で実行した。索引は直す前のコードで作り直され、凡例に in-progress が無いままコミットされた。レビューのサブエージェントの指摘で気づき、新しいビルドで作り直した（fixup）。そのあと self-improve に渡した #297 でも、self-improve が PATH の renga で `renga done 297` を実行し、索引が同じように古い形に戻った。同じ種類のミスがセッション内で2回起きた。

## そのとき何が見えていたか

AGENTS.md と commit スキルは、issue を close するのに `renga done <N>` を使うと書いている。どちらも、renga 自身の索引の作り方を変えたときに、PATH の renga ではなく手元のビルドを使うことには触れていない。PATH の renga が src より古いことは、セッションの前半で `renga --version` を見て知っていた。self-improve に渡すときも、このことを伝えなかった。

## 推測

renga は自分自身の issue を renga で管理している。そのため、issue ファイルや索引を書くコードを変えたときは、PATH の renga（リリース版）と src の動きが食い違う。手順は `renga` を名前で呼ぶので、どちらの renga が動くかを確かめないまま、PATH のほうが使われる。
