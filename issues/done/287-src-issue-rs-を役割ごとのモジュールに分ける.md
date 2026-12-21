---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
closed_at: 2026-12-21T11:12:50+09:00
---


# src/issue.rs を domain と store の層に分ける

## 問題

`src/issue.rs` は 2,284 行あり（2026-12-21 時点）、うち約 1,170 行がコード、残りが unit テスト。次の役割が同居している。

- issue のモデルと読み込み（`Status`・`Priority`・`Issue::parse`）
- issue の探索（`find_issue`・`find_active_issue`・`find_editable_issue`・`collect_issue_files`・`all_issues`）
- ラベルの検証と絞り込み（`validate_label`・`LabelFilter`）
- frontmatter の編集（`edit_frontmatter` と `set_*` / `remove_*`）
- ファイルの移動とディレクトリ形式の変換（`relocate_issue`・`convert_flat_to_dir`）
- ファイル名と ID の解析（`extract_id`・`is_issue_file_name`・`make_slug`）

どの変更もこのファイルに集まるので、影響の範囲を読みにくい。

## 進め方（案）

ARCHITECTURE.md の Layers 節（#290）に従い、まず層ごとに分け、その中で上の役割ごとのサブモジュールに分ける。振る舞いは変えない（`refactor:`）。

- domain: `Status`・`Priority`・`Issue` のモデル、ラベル（`validate_label`・`LabelFilter`）、frontmatter の編集（`edit_frontmatter`・`set_*`・`remove_*`・`split_frontmatter`・`frontmatter_has_type`・`insert_type_field`）、状態遷移の規則（`set_status_and_times`・`set_status_for_transition`）、`replace_or_prepend_heading`
- store: ファイル名の形式（`extract_id`・`is_issue_file_name`・`issue_file_id`・`id_prefix`・`make_slug`）、配置（`canonical_status_dir`・`validate_area_for_group_by`・`status_dir_name`・`is_dir_based`・`issue_root`）、探索（`find_*`・`collect_issue_files`・`all_issues`・`explicit_frontmatter_status`・`ActiveIssuePath`・`StatusDirectoryMismatch`）、`next_id`、移動と変換（`relocate_issue`・`convert_flat_to_dir`）、`Issue::load`
- `lib.rs` の `Context`・`FbimError` を store に移す。`Context` の `status_dir`・`canonical_dir`・`check_issues_dir` も同じ
- domain の `Issue::parse` は、ID と、タイトルが無いときの代わりの名前を呼び出し側から受け取る。今はパスから読んでいる（`extract_id`・`title_or_stem`）。`path` は値として持ち続けてよい
- 層の規則に反している次の箇所を直す
  - 出力: `StatusDirectoryMismatch::warn`、`all_issues` の読めないファイルの警告、`set_status_for_transition` の警告、`Context::canonical_dir` の警告。警告を値として返し、commands が表示する
  - 時計: `now_rfc3339` を commands に移す。ARCHITECTURE.md の `src/issue.rs` 節に関数名が出ていないことを確かめる
- 検査テストを足す（rust-analyzer の tidy テストと同じ方式）
  - domain のソースに、`std::fs`・`std::env`・`std::io`・`std::process`・`walkdir`・`print!`・`println!`・`eprint!`・`eprintln!`・`dbg!`・時計の読み取り（`::now(`）・上の層への参照（`crate::store`・`crate::commands`・`crate::cli`）が無いこと
  - store のソースに、出力のマクロと時計の読み取りが無いこと
- ARCHITECTURE.md の Code map を同じコミットで更新する

コマンドが直接行っているファイル操作は、#288（done・pending・in-progress）と #301（残りのコマンド）で store に寄せる。

## 前提

#286（公開範囲を絞る）は済んでいる。モジュールはすべて非公開なので、関数の置き場所を変えても公開 API は変わらない。

`validate_area_for_group_by` は、最初の案では domain に置いていた。area がステータスのディレクトリ名とぶつからないかを調べる配置の規則で、`make_slug` も呼ぶので、store に置いた。
