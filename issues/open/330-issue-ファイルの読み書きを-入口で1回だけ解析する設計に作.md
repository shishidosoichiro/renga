---
type: Issue
schema_version: 1
status: open
priority: high
area: core
labels: []
created_at: 2026-12-23T16:39:46+09:00
---

# issue ファイルの読み書きを、入口で1回だけ解析する設計に作り直す

v0.20.0 の後、issue ファイルの文字列処理のバグを1件ずつ直し続け、修正が新しいバグを生んだ（#324）。コード全体を3つの調査（独立の設計レビュー、domain/store の監査、cli/commands の監査）で調べ、同じ種類の不具合を30件以上再現した。原因は少数の設計上の問題に集まっている。場当たりに直さず、設計を作り直す。

## 原因と直し方

1. **issue ファイルの読み書きが1か所にない**: 境目の判定と `format!("---\n{fm}\n---\n\n…")` の組み立てが複数ある。→ ファイルを入口で1回だけ型（`IssueDocument`）に解析し、書き出しは変えた範囲だけを差し替える1関数にする。範囲の外のバイトは変えない
2. **Markdown を手書きで部分的に解析している**: 見出しの判定が CommonMark とずれる。→ pulldown-cmark の offset 付きイテレータで最初の H1 の範囲を取る
3. **入力を入口で1回だけ解析していない（shotgun parsing）**: 解析に失敗したときの扱いがコマンドごとに違う。status が無いときの解釈が3通り。→ 入口で `Parsed` / `Unparsed { reason }` に分け、後はその値だけを使う
4. **ID とツリーの走査が3通りある**: → `IssueId` 型と走査1本にまとめる
5. **CLI と JSON で検査が別々**: → 1つの入力型に変換して1回だけ検査する。clap の定義を揃える（`ValueEnum`、`flatten`、自由文の `allow_hyphen_values`）
6. **書き込みが原子的でない／判断しながら書く**: → 一時ファイル＋rename の書き込み関数1つ。判断を先に集めてから書く

## 決めたこと（宍戸さん、2026-12-23）

- frontmatter を編集できないとき、状態の遷移はエラーにする（#329）
- CRLF のファイルを受け入れる。書き戻すときは元の改行コードを保つ
- 本文の `# ` 見出しの意味は `update` に揃える。本文の最初の H1 がタイトルになり、タイトルの引数と本文の見出しを両方渡したらエラーにする（`create` も同じ。#323）
- 古い形式のタイトル（`# 123: …`）の互換処理は、読むたびに使うのをやめ、`migrate` が一度だけ書き換える。書き換えるのは数字がそのファイルの ID と同じときだけ

## 進め方

1. 急ぐ不具合を先に直す（#326・#327・#328・#329）
2. 今の挙動をテストで固める。再現した入力をコーパスにし、ファイル全体を比べるテストと proptest の性質のテスト（読んで書き戻すと元に戻る、同じ操作を2回しても1回と同じ）を足す（#321）
3. 上の原因を1つずつ作り直す。挙動を変えない部分は `refactor:`、意図して挙動を変える部分は別の `fix:` にする。全体の設計は Plan モードで出して承認を得る

## 調査で再現した不具合（作り直しで消えることを確かめる）

- 本文が CRLF のファイルでタイトルを変えると、本文全体が LF になる
- 改行を含むタイトルが通り、本文に `---` や開いたままのフェンスが入る
- 空のタイトル・空白だけのタイトルが CLI では通り、JSON では拒まれる
- `404: page not found` のタイトルが `page not found` になる
- HTML コメントの中の `# ` 行がタイトルになり、`update --body` でコメントが壊れる
- 字下げした見出し・閉じの `#`・setext の見出しを CommonMark どおりに扱わない
- 見出しの無いディレクトリ型の issue で `update --body` すると、タイトルが `README` になる
- 空の frontmatter・重複キーのファイルで、タイトルの変更と `--body` だけが検査を通らずに書き換える
- `--body` が前後の改行を落とさない。本文の正規化が4通りある
- status が無い issue を `update` と `migrate` が `open/` へ動かす（validate は fd530c5 で直した）
- `migrate` が読めないファイルで途中で止まる。解析できない issue の置き場が migrate だけ違う
- `issues/README.md` の書き込みに失敗すると、issue を作ったのに exit 1 になる
- `validate --auto-correct` が重複 ID を検出する前にファイルを動かす
- `-` で始まる値（`--body "- x"`・`--assignee -bot`・タイトル）を拒む
- `create` と `update` で、空文字の milestone・assignee・area の扱いが違う
- `--slug` を検査しない（`""`・空白・`/`）
- `reopen` と `pending` で、すでにその状態の issue への扱いが違う。`done 1 1` が2回目で失敗する
- `show +1`・`done +1` が issue 1 に当たる。ID の上限でパニックする。`README.md` の無いディレクトリを ID として数える
- frontmatter の無いファイル・BOM 付き・閉じていないファイルで、YAML のコメントがタイトルになる
- `Priority` だけ未知の値で frontmatter 全体が捨てられる。`status: ''` が spec の「missing status」と違い Unknown になる
- `issues/README.md` の表で、タイトルの `|` や空白入りの slug が崩れる
- `EDITOR="code -w"` のように引数を含むエディタを起動できず、エディタの終了コードも見ない

## 追記（#326 の修正で分かったこと）

- **大文字小文字だけが違うディレクトリ**: `issues/Core/open` にある area `core` の issue を、正しい場所（`core/`）へ直す処理が無い。大文字小文字を区別しないファイルシステムでは、`reopen`・`validate --auto-correct`・`migrate` はエラーや警告で止まるだけである。直すには、一時名を経由した2段階の改名が要る。「issue の正しい置き場」を返す関数を1つにするときに扱う
- **CI がテストを Linux でしか回さない**: `.github/workflows/ci.yml` は `ubuntu-latest` だけ。#326 は macOS と Windows でしか起きないので、CI では見つからなかった。テストの matrix に macOS と Windows を足す

- **`issues_dir` の値の検査**（#328 のレビューで見つかった）: `issues_dir: .` はプロジェクトの `README.md` を issues の README で上書きする。`~`・`null` は文字どおりの名前のディレクトリを作る。前後の空白が値に残る。`.renga.yml` を読めないときのエラーにパスが付かない

- **#329 の修正で分かったこと**: `edit`・`update` は、done/ にあって frontmatter を読めない issue を開けない（`active_issue_at` が `explicit_frontmatter_status` のエラーを返す）。状態の遷移がエラーで止まるようになったので、直す手段はエディタでの直接編集だけになっている。BOM 付きのファイルのエラーは「no frontmatter」で、原因が分からない。CRLF を受け入れる対応は、#329 と同じリリースに入れる（Windows の `core.autocrlf=true` では issue がすべて CRLF になり、遷移がすべて失敗するため）

## 決めたこと（宍戸さん、2026-12-24）

- すでにその状態にある issue への遷移は、何もせず成功する（exit 0、ファイルは変えない）。`done 1 1` も成功する。置き場がずれていれば正しい場所へ移す
- status が無い issue（キーが無い、または値が空）は、どのコマンドも status を推測しない。`update`・`migrate` は動かさずに警告し、`validate` が報告する。遷移コマンドは status を書くので直る
- BOM 付きのファイルを受け入れる。書き戻すときも BOM を残す
- `renga edit` は VISUAL→EDITOR→vi の順にエディタを選ぶ。値はシェルと同じ規則で分けて、直接起動する（Windows でも sh に頼らない）。終了コードが 0 でなければエラーにする

## 作り直しの段階

0. 今の挙動をテストで固める（#321）。CI を macOS・Windows でも回す
1. `IssueDocument`（入口で1回だけ解析する型）と、書き出しの関数1つ。見出しを pulldown-cmark で判定する。CRLF・BOM を受け入れる。古い形式のタイトルは migrate で書き換える。この後で v0.21.0 のリリースを相談する
2. 入口で `Parsed`/`Unparsed` に分け、走査を1本にする
3. `IssueId` 型
4. CLI と JSON の入力を1つの型にする
5. 原子的な書き込みと、計画してから実行する書き込み
6. 周辺（README の表のエスケープ、エディタの起動、`issues_dir` の検査）

## 調べて分かったこと

- pulldown-cmark 0.13 の `into_offset_iter` は、見出しの範囲を CommonMark どおりに返す。ただし引用やリストの中の `# ` も H1 として返すので、一番外の段だけを数える
- yaml-edit 0.3.6 は CRLF の YAML をそのまま編集でき、足したキーの行も CRLF で書く。serde-saphyr は CRLF と BOM 付きの YAML を読める

## 段階 0 で分かったこと（作り直しで消えることを確かめる）

- 本文を付けずに `create` すると、ファイルが空行で終わる（`# Title\n\n`）。`create`・`update --body -` で標準入力から読んだ本文も、末尾の改行を落とさないので空行で終わる。テストの期待値はこの挙動のまま固めた（`tests/integration.rs` の `masked`）
- 末尾に改行の無い本文でタイトルを2回変えると、1回目と2回目で結果が違う。見出しを前に付ける経路は本文をそのまま残し、置き換える経路は末尾に改行を足すため。proptest の性質は、直すまで末尾に改行のある本文に限っている（`src/domain/proptests.rs`）
- Windows の renga は、出力のパスを `\` で区切る（cargo と同じ）。テストは OS の区切りで期待値を書く
