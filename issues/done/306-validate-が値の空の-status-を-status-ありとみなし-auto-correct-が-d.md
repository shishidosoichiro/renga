---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [bug, found_at:0.19.0, since:0.14.0, fixed_at:0.20.0]
created_at: 2026-12-21T17:17:05+09:00
closed_at: 2026-12-21T19:56:33+09:00
---

# validate が値の空の status: を status ありとみなし、--auto-correct が done の issue を open に動かす

## 現象

frontmatter に値の空の `status:` を書いた issue が `issues/done/` にあると、`renga validate` は「status directory mismatch」を報告する。`--auto-correct` はそのファイルを `open/` に動かす（2026-12-21、#275 のレビューで確認。v0.14.0 からの挙動）。

- `Issue::parse` は、空の値を `fm.status.unwrap_or(Status::Open)` で open とみなす（`src/domain/issue.rs`）
- validate の `has_status` は「`status` キーがあるか」で判定するので、空の値でも true になる

spec.md の validate 節は「`--auto-correct` moves files to the directory declared by frontmatter status」と書いている。この例では、frontmatter は status を宣言していない。`src/store/find.rs` の `explicit_frontmatter_status` も、空の `status:` を「明示されていない」（`None`）とみなす。

## 対応案

- validate の `has_status` を、`frontmatter_status` が `Some` を返すか（値のある status か）で決める。find.rs と意味がそろう
- 空の `status:` は「missing status」（エラー）になり、出力が変わる。integration テストを足す
