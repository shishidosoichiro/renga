---
type: Issue
schema_version: 1
status: done
priority: high
area: core
labels: []
closed_at: 2026-12-21T09:13:33+09:00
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
| cli | 引数の定義（clap） | 触れない |

依存の向きは entry（`main.rs`・`lib.rs` の `run`）→ commands → store → domain の一方向。domain はほかの層に依存しない。

cli もほかの層に依存しない。各コマンドは自分の `*Args` を cli から受け取るので、cli は entry と commands が使うデータの定義として扱う。最初の案は「cli → commands」と書いていたが、実際の依存は逆向きだったので直した。

## 決定（ARCHITECTURE.md の Layers 節）

層の表と規則は、ARCHITECTURE.md の Layers 節を正とする。上の表は最初の案で、レビューを受けて次の点を変えた。

- 表に entry の行を足した。commands の欄に、共有のヘルパーを含めた
- store の欄に、ファイル名の形式（ID・slug）、`.renga.yml` の読み込み、プロジェクトルートの探索、`Context`・`FbimError` を含めた
- ID・slug のように保存の仕方に依るコードは、パスを組み立てるだけでも store に置く。domain の `Issue` は ID を呼び出し側から受け取る
- 層を飛ばして下の層を使ってよい（例: commands → domain）。上の層は使わない

不変条件は次の3つ。

- 画面に出力するのは commands と entry だけ。domain と store は、警告を値として返す
- 時計を読むのは commands だけ。読んだ時刻を引数で下の層に渡す
- 保存の仕方に依るコードは store に置く（上の3つ目）

規則より前に書かれたコードは、次の issue で移す。

- #287: `issue.rs` を domain と store に分ける。`Context`・`FbimError` を store に移す
- #288: done・pending・in-progress の共通化
- #301: 残りのコマンドが直接行っているファイル操作

規則の検査は、#287 でコードを移したあとにテストで行う。domain のソースに `std::fs`・`walkdir`・`println!`/`eprintln!`・上の層への参照が無いことを確かめる（rust-analyzer の tidy テストと同じ方式）。crate を分けて依存を強制する方式は、この規模では過剰なので採らない。

参考: rust-analyzer の architecture.md は、不変条件を "Architecture Invariant" として明記し、その多くは、コードに意図して無いものを述べている。https://github.com/rust-analyzer/rust-analyzer/blob/d7c99931d05e3723d878bea5dc26766791fa4e69/docs/dev/architecture.md

### 採らないもの

ヘキサゴナルアーキテクチャや DDD の本格導入（ポートとアダプタ）。保存先はファイルシステムだけで、差し替える予定が無い。差し替え用の抽象は使われず、AGENTS.md の「過剰な一般化をしない」に反する。再検討の条件: ファイルシステム以外の保存先（例: リモートの API）を扱うことになったとき。

## 進め方（案）

1. この層の規則を ARCHITECTURE.md に書き、設計として合意する
2. #287（`issue.rs` の分割）を「層ごとに分ける」に、#288（状態変更コマンドの共通化）を「共通処理をどの層に置くか」を含む形に直す
3. 順番: #286 → この issue（ARCHITECTURE.md）→ #287 → #288・#301

## 出典

- The Rust Programming Language 12.3 "Refactoring to Improve Modularity and Error Handling": main を薄くし、ロジックをテストできる場所へ移す https://rust-lang.github.io/book/ch12-03-improving-error-handling-and-modularity.html
- Gary Bernhardt "Functional Core, Imperative Shell"（Destroy All Software, 2012）

