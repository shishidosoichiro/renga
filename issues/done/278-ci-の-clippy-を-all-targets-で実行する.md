---
type: Issue
schema_version: 1
status: done
priority: medium
area: ci
labels: []
closed_at: 2026-12-20T23:32:44+09:00
---

# CI の clippy を --all-targets で実行する

## 問題

CONTRIBUTING.md と review エージェントは `cargo clippy --all-targets -- -D warnings` を実行する（#277）。CI（`.github/workflows/ci.yml`）は `cargo clippy -- -D warnings` のままで、テストのターゲットを lint しない。

## やること

README.md・README.ja.md の開発コマンドは #277 で揃えた。CI の clippy を `--all-targets` に揃える。#277 の時点で `--all-targets` は既存コードで通ることを確かめてある。

## 対応（2026-12-20）

重複して起票した #296 の側で直した（b9019a2）。
