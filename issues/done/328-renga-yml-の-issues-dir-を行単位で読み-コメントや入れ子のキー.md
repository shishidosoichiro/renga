---
type: Issue
schema_version: 1
status: done
priority: high
area: config
labels: [found_at:0.20.0]
created_at: 2026-12-23T16:39:24+09:00
closed_at: 2026-12-23T16:55:03+09:00
---

# .renga.yml の issues_dir を行単位で読み、コメントや入れ子のキーを誤読する

`src/store/project.rs` の `read_issues_dir_from_yml` は、`.renga.yml` の `issues_dir` を YAML パーサを使わずに行単位で読む。`Config::load` も同じキーを正しく読むが、issues ディレクトリの決定には手書きの方が使われる。

## 再現

- `issues_dir: tickets  # where issues live` → `renga init` が `tickets  # where issues live` という名前のディレクトリを作る。`info` には2つの食い違う値が出る
- 別のキーの下に字下げした `issues_dir: "X"` → `X/` を issues ディレクトリとして使う

## 方針

手書きの読み手を消し、`Config::load` の結果から issues ディレクトリを決める。

