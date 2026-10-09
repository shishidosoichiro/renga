---
type: Issue
schema_version: 1
status: open
priority: high
area: core
labels: []
---

# 内部構成を層に分け、依存の向きを ARCHITECTURE.md で定める

## 問題

内部構成に、層の境界と依存の向きの規律が無い。ARCHITECTURE.md は今の構成を説明しているが、構成そのものの規則は定めていない。

最近のバグは、どれも境界が無いことから生じた。
- v0.18.0 の破壊的変更: 内部の関数がそのまま公開 API になっていた（#286）
- CI の失敗（#284）: ディレクトリを辿る順番というファイルシステムの事情が、`reopen` の判断に漏れていた（#285）
- #269・#272: 同じ frontmatter を、経路ごとに別の方法で読み書きしていた（#289）

今のコードでは、`src/issue.rs` に issue のモデルとファイルシステムの探索が同居している（例: `Status` と `find_issue`）。`src/commands/done.rs` などは、読み込み・編集・移動を自分で行っている。

## 案: 純粋な中核と、入出力を担う外殻に分ける

判断のロジックを、ファイル操作と画面出力から切り離す（functional core, imperative shell）。

| 層 | 役割 | ファイルシステム |
|---|---|---|
| domain | issue・状態・ラベル・状態遷移の規則、frontmatter の編集（テキストを受け取りテキストを返す） | 触れない |
| store | ディレクトリの配置規則、探索・移動・書き込み、README の生成 | 触れる |
| commands | store と domain を呼び出し、結果を出力する | store を通してだけ |
| cli | 引数の解析（clap） | 触れない |

依存の向きは cli → commands → store → domain の一方向。domain はほかの層に依存しない。

### 採らないもの

ヘキサゴナルアーキテクチャや DDD の本格導入（ポートとアダプタ）。保存先はファイルシステムだけで、差し替える予定が無い。差し替え用の抽象は使われず、AGENTS.md の「過剰な一般化をしない」に反する。再検討の条件: ファイルシステム以外の保存先（例: リモートの API）を扱うことになったとき。

## 進め方（案）

1. この層の規則を ARCHITECTURE.md に書き、設計として合意する
2. #287（`issue.rs` の分割）を「層ごとに分ける」に、#288（状態変更コマンドの共通化）を「共通処理をどの層に置くか」を含む形に直す
3. 順番: #286 → この issue（ARCHITECTURE.md）→ #287 → #288

## 出典

- The Rust Programming Language 12.3 "Refactoring to Improve Modularity and Error Handling": main を薄くし、ロジックをテストできる場所へ移す https://rust-lang.github.io/book/ch12-03-improving-error-handling-and-modularity.html
- Gary Bernhardt "Functional Core, Imperative Shell"（Destroy All Software, 2012）

