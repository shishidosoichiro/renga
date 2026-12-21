---
type: Issue
schema_version: 1
status: open
priority: medium
area: core
labels: []
created_at: 2026-12-21T09:12:08+09:00
---

# コマンドが直接行っているファイル操作を store に寄せる


## 問題

ARCHITECTURE.md の Layers 節（#290）は、commands がファイルシステムに store を通してだけ触れると定めた。今は `src/commands/` の多くのファイルが、`std::fs`・`WalkDir`・`Path::exists` を直接使っている（2026-12-21 に grep で確認: completions・create・done・in_progress・info・init・migrate・pending・reopen・show・update・validate）。

このうち `done`・`pending`・`in_progress`（と `reopen`）は #288 で共通化するときに寄せる。残りのコマンドを受け持つ issue が無かったので、この issue で扱う。

## 進め方（案）

- #287（`issue.rs` を domain と store に分ける）のあとに行う。寄せ先の store モジュールがそこでできるため
- コマンドごとにファイル操作を store の関数に移す。振る舞いは変えない（`refactor:`）
- 寄せ終わったら、commands のソースに `std::fs`・`walkdir` が無いことを確かめるテストを、#287 で足す検査テストに加える
