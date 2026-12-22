---
type: Issue
schema_version: 1
status: done
priority: medium
area: agent
labels: []
created_at: 2026-12-22T09:27:27+09:00
closed_at: 2026-12-22T10:21:44+09:00
---

# /install のローカルビルドで /usr/local/bin にコピーしない

## 観測

`/install` スキルの B（ローカルのビルドから入れる方法）は、`target/release/renga` を `~/.cargo/bin/renga` と `/usr/local/bin/renga` の両方にコピーする。A（`cargo install renga`）は `~/.cargo/bin` だけを置き換える。

そのため、B のあとに A で入れると、`/usr/local/bin/renga` だけが古い版のまま残る。v0.20.0 を A で入れたとき、`/usr/local/bin/renga` は 0.17.0 のままだった。PATH で `~/.cargo/bin` が先のシェルでは気づかないが、PATH の順序が違う環境では古い版が動く。

## 提案

B でも `~/.cargo/bin` にだけ入れる。A と B が同じ場所を置き換えるので、古い版が残らない。手段は `cargo install --path .` が候補（コピーの手順も不要になる）。

## 完了条件

- `.claude/skills/install/SKILL.md` の B が `/usr/local/bin` にコピーしない
