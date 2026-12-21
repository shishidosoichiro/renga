---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
closed_at: 2026-12-21T13:12:56+09:00
---

# done・pending・in-progress の重複したコマンド実装を共通化する

## 問題

`src/commands/done.rs`・`pending.rs`・`in_progress.rs` は、ほぼ同じコードの複製になっている。`done.rs` と `pending.rs` の差分は、引数の型名・状態の文字列・コメントだけだった（2026-10-09 に diff で確認）。

バグを直すときは、3か所を同じように直す必要がある。直し漏れると、コマンドごとに挙動がずれる。

## 進め方（案）

- 状態を受け取る共通の関数（例: `transition(ids, status, ctx)`）に寄せ、3つのコマンドはそれを呼ぶだけにする
- `reopen` は探し方が違う（done も含めて探す）ので、共通化できる範囲を確かめてから決める
- 共通の関数は commands 層のヘルパーに置く。表示と終了コードを決めるのは commands だからである（ARCHITECTURE.md の Layers 節、#290）
  - 読み込み・移動のようにファイルに触れる部分は store の関数を呼ぶ。今の `done.rs` が直接呼んでいる `std::fs::read_to_string` も store に寄せる
  - store が返す警告は、このヘルパーが表示する
- #287 を先に済ませる（#286 は済んでいる）。
- 振る舞いは変えない（`refactor:`）。integration テストがそのまま通ることで確かめる

