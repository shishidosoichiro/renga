---
type: Issue
schema_version: 1
status: done
priority: low
area: core
labels: [bug, found_at:0.19.0, fixed_at:0.20.0]
created_at: 2026-12-21T23:29:06+09:00
closed_at: 2026-12-21T23:41:23+09:00
---

# 読めないディレクトリの中の issue を見落とす（ディレクトリ型 issue の README、validate・migrate）

## 現象

読めないディレクトリの中にある issue を、エラーにせず黙って見落とす経路が2つある。#307 のレビューで見つかった（2026-12-21）。

1. **ディレクトリ型 issue の README**: `src/store/find.rs` の走査は、ディレクトリ型 issue の `README.md` を `exists()` で確かめる。そのディレクトリが読めない（例: chmod 000）と `exists()` は false を返し、issue が無いものとして飛ばす。
   - 再現: `issues/done/5-b/README.md` を置いて `5-b` を chmod 000 にし、`renga create X --id 5` を実行する。exit 0 で `issues/open/5-x.md` ができ、ID 5 が重複する。
   - ID で引くコマンド（`find_only_issue`）も、その中の重複を見落とす。
   - #307 の前の `find_issue` も同じ `exists()` を使っていたので、以前からある。
2. **validate と migrate**: `collect_issue_files` は読めないディレクトリを黙って飛ばす。そのため `validate` の重複検出は、その中の重複を見逃す。`migrate` も、その中の issue を移さない。

## 対応案

- ID で引く経路では `readme.try_exists()?` を使い、読めなければエラーにする
- `validate` は、読めないディレクトリを warning（または error）として報告する。`migrate` は、移せなかったディレクトリを報告する
