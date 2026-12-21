---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
created_at: 2026-12-21T09:12:08+09:00
closed_at: 2026-12-21T15:36:57+09:00
---

# コマンドが直接行っているファイル操作を store に寄せる


## 問題

ARCHITECTURE.md の Layers 節（#290）は、commands がファイルシステムに store を通してだけ触れると定めた。今は `src/commands/` の多くのファイルが、`std::fs`・`WalkDir`・`Path::exists` を直接使っている（2026-12-21 に grep で確認: completions・create・done・in_progress・info・init・migrate・pending・reopen・show・update・validate）。

このうち `done`・`pending`・`in_progress`・`reopen` の `read_to_string` は、#288 で store の `read_issue_file` に寄せた。`reopen` に残る `Path::exists`（移動先に open の issue が既にあるかの検査）と、残りのコマンドを受け持つ issue が無かったので、この issue で扱う。

## 進め方（案）

- #287（`issue.rs` を domain と store に分ける）のあとに行う。寄せ先の store モジュールがそこでできるため
- コマンドごとにファイル操作を store の関数に移す。振る舞いは変えない（`refactor:`）
- 寄せ終わったら、commands のソースに `std::fs`・`walkdir` が無いことを確かめるテストを、#287 で足す検査テストに加える
