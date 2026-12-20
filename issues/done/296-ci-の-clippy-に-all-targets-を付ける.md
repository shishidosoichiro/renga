---
type: Issue
schema_version: 1
status: done
priority: medium
area: ci
labels: []
created_at: 2026-12-20T21:27:01+09:00
closed_at: 2026-12-20T23:08:55+09:00
---

# CI の clippy に --all-targets を付ける

ci.yml は `cargo clippy -- -D warnings` を実行し、テストのコードを lint しない。CONTRIBUTING.md の手順は `cargo clippy --all-targets -- -D warnings` なので、手元では通るが CI では見ない箇所がある。CI を CONTRIBUTING に揃える。#294 のレビューで見つけた。

#278 と同じ内容だった。起票前に既存の issue を検索しなかった。
