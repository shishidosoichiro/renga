---
type: Issue
schema_version: 1
status: done
priority: low
area: core
labels: [bug, found_at:0.19.0, fixed_at:0.20.0]
created_at: 2026-12-21T23:41:23+09:00
closed_at: 2026-12-22T07:01:19+09:00
---

# validate が読めない issue ファイルで検査全体を止める

## 現象

`renga validate` は、読めない issue ファイル（ディレクトリ型 issue の README を含む）があると、`read_issue_file(path)...?` でその場で失敗し、ほかの issue を検査しないまま終わる（`src/commands/validate.rs`）。

一方、読めないディレクトリは #308 から「cannot be read」という error の finding として報告し、検査を続ける。ファイルとディレクトリで扱いが食い違う。#308 のレビューで指摘された（2026-12-21）。

## 対応案

- 読めないファイルも「cannot be read」の finding にして、検査を続ける
- 合わせて、finding に原因（`Permission denied` など）を載せるかを決める。今の `Finding.message` は `&'static str` なので、原因を落としている
