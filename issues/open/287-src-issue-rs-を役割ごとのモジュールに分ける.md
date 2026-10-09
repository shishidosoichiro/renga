---
type: Issue
schema_version: 1
status: open
priority: medium
area: core
labels: []
---

# src/issue.rs を役割ごとのモジュールに分ける

## 問題

`src/issue.rs` は 2,094 行あり、うち約 1,200 行がコード、残りが unit テスト。次の役割が同居している。

- issue のモデルと読み込み（`Status`・`Priority`・`Issue::parse`）
- issue の探索（`find_issue`・`find_active_issue`・`find_editable_issue`・`collect_issue_files`・`all_issues`）
- ラベルの検証と絞り込み（`validate_label`・`LabelFilter`）
- frontmatter の編集（`edit_frontmatter` と `set_*` / `remove_*`）
- ファイルの移動とディレクトリ形式の変換（`relocate_issue`・`convert_flat_to_dir`）
- ファイル名と ID の解析（`extract_id`・`is_issue_file_name`・`make_slug`）

どの変更もこのファイルに集まるので、影響の範囲を読みにくい。

## 進め方（案）

- 上の役割ごとにサブモジュールへ分ける。振る舞いは変えない（`refactor:`）
- ARCHITECTURE.md の Code map を同じコミットで更新する

## 前提

#286（公開範囲を絞る）を先に済ませる。そうしないと、関数の置き場所を変えるだけで公開パスが変わり、破壊的変更になる。

