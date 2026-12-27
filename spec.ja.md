# Renga 仕様

File-Based Issue Management の仕様。

---

## ディレクトリ構造

```
issues/
  README.md           open・in-progress・pending の issue の一覧（renga が自動生成）
  open/
    N-name.md         open な issue
  in-progress/
    N-name.md         作業中の issue
  pending/
    N-name.md         保留中の issue
  done/
    N-name.md         完了した issue
  unknown/
    N-name.md         frontmatter がないか parse できない issue
```

`.renga.yml` で `group_by: [area]` を設定すると、status の上に area のディレクトリ階層が加わる（`issues/<area>/<status>/N-name.md`）。詳細は「`.renga.yml` の仕様」を参照。

## ファイル命名規則

2種類のレイアウトを混在して使用できる。

**フラットファイル**（デフォルト）:
```
N-short-name.md
```

**ディレクトリ形式**（`--dir=true` で作成。添付ファイルやメモを issue と同じ場所に置ける）:
```
N-short-name/
  README.md     issue の本文（フラットファイルと同じ形式）
  ...           その他のファイル
```

ディレクトリ形式 issue の中身は renga から見て不可分である。`N-short-name/` 配下のファイルは `N-slug.md` という名前であっても独立した issue として走査されず、その番号が ID を予約することもない。issue を表すのは `README.md` のみ。

- `N`: 正の整数（ゼロ埋めなし）。`renga create` が既存ファイルの最大番号 + 1 を割り当てる
- `short-name`: ケバブケースの短い説明（Unicode の英数字・ハイフンのみ、80バイト以内）

**ID はファイル名またはディレクトリ名から取得する。** frontmatter や本文には ID を持たない。

**後方互換**: 旧来の4桁・5桁ゼロ埋め ID（`0042-*.md`, `00042-*.md`）は引き続き読み込める。新規 issue は常にゼロ埋めなしで作成する。

`renga update <ID> --dir=true` でフラットファイルをディレクトリに展開、`--dir=false` でディレクトリをフラットファイルに畳み込む（`README.md` 以外のファイルがある場合はエラー）。

## frontmatter

frontmatter は、ファイルの先頭の `---` 行から始まり、次の `---` だけの行で終わる。`----` のように `---` で始まるだけの行では終わらない。

行末の改行は LF でも CRLF でもよい。ファイルの先頭に BOM（バイト順マーク）があってもよい。renga がファイルを編集するときは、BOM を残す。すべての行が同じ改行で終わるファイルでは、renga が足す行と変える行もその改行で書き、renga が変えない行の改行はそのまま残る。2種類の改行が混ざったファイルでは、renga が frontmatter に書く行の改行はどちらにもなりうる。渡したタイトル・本文・追記の改行（LF・CRLF・CR）は、開きの `---` 行の改行に揃える。新しく作るファイルは、LF で書き、BOM を付けない。

```markdown
---
type: Issue                 # 省略可能（このフィールドが導入される前に作成したファイルには含まれない）
schema_version: 1           # 省略可能（このフィールドが導入される前に作成したファイルには含まれない）
status: open
priority: high/medium/low   # 省略可能
area: エリア名              # 省略可能（例: core, cli, docs）
labels: []
milestone: v1.0             # 省略可能（例: v1.0, 2026-Q3, sprint-3）
assignee: alice             # 省略可能（担当者）
created_at: 2026-12-18T14:03:00+09:00  # renga が書く（後述）
started_at: 2026-12-18T15:10:42+09:00  # renga が書く（後述）
closed_at: 2026-12-19T11:02:05+09:00   # renga が書く（後述）
---
```

通常の読み取り・一覧表示では frontmatter は省略可能。省略した場合は `status: unknown`、`priority` は `-`（unknown）、`area` は空（グループなし）として扱う。一方で `renga validate` はより厳密に検査し、frontmatter がない、parse できない、または frontmatter に `status` フィールドがないファイルを error として報告する。これにより、作業完了前に壊れた issue ファイルを検出できる。

`status` frontmatter フィールドが issue status の正とする情報源。ステータス別ディレクトリ（`open/`, `pending/`, `in-progress/`, `done/`）は発見性のための同期済みレイアウトである。ファイルが frontmatter の status と異なるディレクトリに置かれている場合、`renga validate` は error として報告する。`renga validate --auto-correct` は frontmatter の status に合わせてファイルを移動する。

`schema_version` は frontmatter のフォーマットバージョンを示す。新規作成ファイルには `schema_version: 1` が含まれる。このフィールドがない旧ファイルは内部的に `None`（不在）として保持され、ツールはバージョン 1 と同等に扱う。

`type` は、[Open Knowledge Format（OKF）](https://github.com/GoogleCloudPlatform/knowledge-catalog/blob/main/okf/SPEC.md) の文書を読むツールに対して、このファイルが issue であることを示す。OKF で必須のキーは `type` だけである。新規作成ファイルには `type: Issue` が含まれる。renga は読み込み時にこのフィールドを必須としない。`renga migrate` は、frontmatter に `type` キーがない issue すべてに、frontmatter の最初のキーとして `type: Issue` を追加する。すでに `type` を持つファイル（値は問わない）、frontmatter を parse できないファイル、frontmatter にキーが1つもないファイルは変更しない。

`area`・`priority`・`milestone`・`assignee` は frontmatter がある場合でも省略可能。`area` を省略すると issue はグループなし扱いになり、`issues/README.md` では見出しなしで表示される。`priority` を省略すると `medium` がデフォルトになる。`milestone` を省略するとどのマイルストーンにも属さない。`assignee` を省略すると担当者なしとなる。

**状態が変わった日時**

renga は frontmatter に3つの日時を記録する。値は [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339) の日時で、秒まで持ち、書いた時点のシステムのタイムゾーンの UTC からの時差を付ける（例 `2026-12-18T14:03:00+09:00`）。システムのタイムゾーンが分からないときは UTC（`+00:00`）で書く。

| フィールド | 意味 |
|---|---|
| `created_at` | issue を作成した日時 |
| `started_at` | 最初に `in-progress` にした日時 |
| `closed_at` | 最後に `done` にした日時 |

各フィールドは値を1つだけ持ち、履歴は持たない。

| コマンド | `created_at` | `started_at` | `closed_at` |
|---|---|---|---|
| `create` | 書く | — | — |
| `in-progress`、`update --status in-progress` | — | 無いときか空のときだけ書く。2回目以降の着手では最初の値を残す | 消す |
| `done` | — | 変えない（着手していなければ無いまま） | 書く。前の値は上書きする |
| `pending`、`reopen`、`update --status open\|pending` | — | 変えない | 消す |

このため `closed_at` があるのは `done` の間だけである。`closed_at` から `started_at` を引くと、最初の着手から最後の完了までの時間になる。reopen 後のやり直しの時間も含む。

これらのフィールドは省略可能である。renga が日時を記録する前に作った issue にはどれも無く、renga は埋めない。無いことは「不明」を意味する。renga は日時を自分で書くだけで、`create --json`・`update`・フラグからは設定できない。直すときはファイルを編集する（`renga edit`）。renga は文字列なら書かれたとおりに読み、日時かどうかは確かめない。リストのように文字列でない値があると、`milestone` や `assignee` と同じく、その issue を読めなくなる。

`renga list --json` と `renga show --json` は、`created_at`・`started_at`・`closed_at` をファイルに書かれたとおりに出す。フィールドが無ければ `null` を出す。

**status の値**

| 値 | 意味 |
|---|---|
| `open` | 対応が必要。作業対象 |
| `pending` | 決定待ち・確認待ち。作業保留 |
| `in-progress` | 現在作業中 |
| `done` | 完了（`done/` に移動済み） |
| `unknown` | frontmatter がないか parse できない。renga では書き込めない読み取り専用の状態 |

**priority の意味**

| 値 | 意味 |
|---|---|
| `high` | すぐに対応が必要 |
| `medium` | 要対応だが緊急ではない |
| `low` | 提案・改善の余地 |
| `-` | 不明 — frontmatter がないかフィールドが欠落。読み取り専用 |

## タイトル

**タイトルは本文の最初のレベル1の見出しの文字である。** frontmatter にはタイトルを持たない。

見出しは CommonMark と同じ規則で読む。`# タイトル`（字下げは3つまで。閉じの `#` があってもよい）と、`===` の行を下に引いた行は、どちらもレベル1の見出しである。コードブロック・HTML ブロック（コメントなど）・引用・リスト項目の中の `#` 行はタイトルにしない。そのため、コードブロックの中のシェルのコメントがタイトルになることはない。タイトルは見出しの文字を書いたとおりに取り、`#` の記号は除く。各行の前後の空白も除き、setext の見出しの複数の行は空白1つでつなぐ。見出しが無いとき、または見出しに文字が無いときは、ファイル名から `.md` を除いたもの（ディレクトリ型の issue ではディレクトリ名）をタイトルとして使う。

タイトルを変えると（`renga update <ID> <タイトル>`）、その見出しの行だけを `# <タイトル>` に書き換え、行末の改行はそのまま残す。見出しの無い本文には、先頭に `# <タイトル>` と空行を足す。本文が空なら、見出しの行だけになる。

renga がタイトルを書くとき（`create` と `update`）、タイトルの最後の語が `#` だけでできていれば（`C #` など）、その後に ` #` を足して `# C # #` と書く。そうしないと、読み戻したときに最後の `#` が閉じの記号として消えるからである。

## issue ファイルのテンプレート

```markdown
---
schema_version: 1
status: open
priority: medium
area: エリア名
labels: []
created_at: 2026-12-18T14:03:00+09:00
---

# タイトル

何をするかの説明。
```

## コマンド

```
renga init
renga create <title> [--id <N>] [--slug <slug>] [--priority high|medium|low] [--area <area>] [--body <text|-\>] [--milestone <milestone>] [--assignee <assignee>] [--label <label>]... [--no-default-labels] [--dir=true|false]
renga create --json
renga done <ID>...
renga pending <ID>...
renga in-progress <ID>...
renga reopen <ID>...
renga list [--status open|pending|in-progress|done|unknown] [--area <area>] [--label <label>]... [--not-label <label>]... [--milestone <milestone>] [--assignee <assignee>] [--json | --count]
renga show <ID> [--json]
renga edit <ID>
renga update <ID> [<title>] [--priority high|medium|low] [--area <area>] [--status open|pending|in-progress] [--milestone <milestone>] [--assignee <assignee>] [--label <label>]... [--add-label <label>]... [--remove-label <label>]... [--body <text|->] [--append <text|->]
renga update <ID> --dir=true|false
renga update <ID> --json
renga info
renga migrate
renga validate [ID]... [--auto-correct]
renga completions <bash|zsh|fish>
renga help [command]
```

`N` はゼロ埋めなしの整数 ID（例: `42`）。レガシーのゼロ埋め ID（例: `00042`）も受け付ける。

`renga list --label` は、そのラベルを持つ issue に絞り込む。繰り返し指定すると、すべてのラベルを持つ issue に絞り込む（AND）。`--not-label` は、そのラベルを持つ issue を除く。こちらも繰り返し指定でき、ラベルを1つも持たない issue は残る。どちらのフラグでも、値が `*` で終わると、`*` より前の文字列で始まるラベルすべてに一致する（例: `--label 'found_at:*'`）。シェルが `*` を展開しないよう、引用符で囲む。それ以外の値は、ラベルと完全に一致したものだけに一致する。このため、ラベルは `*` で終わってはならない。`create`・`update` はそのようなラベルを拒否する。ただし、すでにあるラベルは `update --remove-label` で外せる。

ラベルは1行の YAML リストとして書き出す（`labels: [bug, 'a: b']`）。renga は、YAML がその文字列以外のものとして読むおそれのあるラベルを引用符で囲む。たとえば `a: b`・`:x`・`#x`・`true`・`yes`・空文字列が該当する。`bug` や `found_at:0.17.0` のような通常のラベルは引用符なしで書く。ラベルには `,`・`[`・`]`・`{`・`}`・改行を含められない。

renga は frontmatter を、行の並びではなく YAML として編集する。フィールドはどの YAML の書き方でもよい。たとえば `labels` をブロック形式のリスト（`- a` を1行ずつ）で書いてもよい。renga がそのフィールドを変えるときは、値全体を置き換える。コメント・キーの順序・renga が知らないキー・変えないフィールドの書式は保つ。frontmatter が YAML として正しくないとき、キーが1つもないときは、`update` はファイルを変えずに失敗する。`done`・`pending`・`in-progress`・`reopen` も同じく、ファイルを変えず、移動もせずに失敗する。状態の遷移は、ファイルを issue として読めないとき（`priority` が未知の値、frontmatter が無い、など）も失敗する。エラーはファイルと問題を示すので、ファイルを直してからもう一度実行する。

`renga list --count` は、条件に合う issue の件数だけを1行で出す。件数が0でも終了コードは 0 である。そのため、スクリプトでは終了コードではなく件数を比べる（`[ "$(renga list --label inbox --count)" -eq 0 ]`）。`--json` とは同時に指定できない。

`renga create --json` は標準入力から 1 つの JSON object を読む。対応フィールドは
`title`（必須）、`id`、`slug`、`priority`、`area`、`body`、`milestone`、`assignee`、`labels`、`no_default_labels`。
positional 引数やフィールド指定フラグとは併用できない。

`renga update <ID> --json` は標準入力から 1 つの JSON object を読む。対応フィールドは
`title`、`priority`、`area`、`status`、`milestone`、`assignee`、`labels`、`add_labels`、
`remove_labels`、`body`、`append`。positional 引数やフィールド指定フラグとは併用できず、
`<ID>` は更新対象の指定として残る。

`--body` は本文を置き換える。新しい本文にレベル1の見出し（「タイトル」の節を参照）があれば、それがタイトルになる。その場合はタイトル（位置引数か JSON の `title`）を一緒に渡せない。見出しの無い本文では、タイトルを保つ。今の見出しを本文の前に置き、issue に見出しが無ければ、ファイル名かディレクトリ名から作った見出しを置く（「タイトル」の節を参照）。`--append` は、ファイルの末尾に空行を1つ挟んでテキストを足す。frontmatter と既存の本文は変えない。空白だけのテキストは拒否する。`--body` と `--append` は併用できない。

renga が書く本文（`create` の本文、`--body`、`--append`）は、先頭と末尾の空行を除き、改行1つで終える。CommonMark と同じく、スペース（U+0020）とタブだけの行も空行とみなす。残る最初の行の字下げは保つので、字下げしたコードブロックで始まる本文は崩れない。renga が書く本文がタイトルだけなら、ファイルはタイトルの行で終わる。

`--milestone` または `--assignee` に空文字列を渡すと、そのフィールドを frontmatter から削除する（例: `renga update 1 --assignee ''`）。

`renga validate` は ID を指定しない場合、`issues/` 配下の全 issue ファイルを検査する。1つ以上の ID を渡すと対象 issue ID だけを検査するが、指定した ID の重複ファイルは引き続き検出する。`--auto-correct` は status ディレクトリ不整合を修正し、frontmatter status が示すディレクトリへファイルを移動する。
frontmatter に `status` の値が無い issue（キーが無い、または値が空）は `missing status` として報告し、移動しない。`issues/` の下に読めないディレクトリや issue ファイル（権限が無い、UTF-8 でないなど）があると、その中の issue を検査できない。そのため validate は、原因を添えて error として報告し、残りの検査を続ける。issue を一覧するコマンド（`list` と、`issues/README.md` を作り直すすべてのコマンド）と `migrate` は、代わりに warning を出す。

issue ファイルが `done/` 配下にあっても frontmatter status が active（`open`、`pending`、`in-progress`）なら、active issue 用コマンドはその issue を操作できる。これは frontmatter status を正とする情報源とみなすためである。この場合、コマンドは warning を表示し、`renga validate <ID> --auto-correct` を推奨する。通常の `status: done` issue は、status を変更するコマンド（`done`・`pending`・`in-progress`・`reopen`）については reopen されるまで対象外である。ただし `update` と `edit` は例外で、done issue のフィールドを直接編集できる。`update` は `--status done` を受け付けないため、これによって issue が done に遷移することはない。

要求した ID のファイルが複数あるとき、ID で issue を引くコマンド（`done`・`pending`・`in-progress`・`reopen`・`update`・`edit`・`show`）はどれも扱わずにエラーにし、それらのファイルを示す。`renga validate <ID>` はそれらを重複として報告する。1つを残して、ほかは改名するか消す。

## `.renga.yml` の仕様

プロジェクトルートに置く設定ファイル。省略可能。

```yaml
issues_dir: issues    # デフォルト: issues

area_order:           # 一覧での area の表示順（省略時はアルファベット順）
  - backend
  - frontend
  - misc

area_labels:          # area の表示名（省略時は area 名をそのまま使う）
  backend: "バックエンド"
  frontend: "フロントエンド"
  misc: "その他"

group_by:             # status の上にネストする追加のディレクトリ階層（省略時は従来通りフラット）
  - area

defaults:             # create に適用する既定値
  dir: false          # create --dir のデフォルト（キー省略時は flat）
  labels: [inbox]     # 新しい issue すべてに付けるラベル（キー省略時はなし）
```

`group_by` は list 型。現時点では要素数1・値は `"area"` のみサポートする（2要素以上、または `"area"` 以外の値はエラー）。

`group_by: [area]` を設定すると、issue は `issues/<area>/<status>/N-name.md` に配置される。`area` はディレクトリ名として `renga create` のスラグ化と同じルール（`make_slug`）で正規化され、`/` を含む非英数字は `-` にまとめられる（実際のネストされたフォルダにはならない）。`area` が未設定の issue は従来通り `issues/<status>/` 直下に置かれる。

`area` の値（スラグ化後）が予約済みのステータスディレクトリ名（`open`・`pending`・`in-progress`・`done`・`unknown`）と衝突する場合、`create`・`update --area` はエラーになる。既存データでこの衝突が見つかった場合、issue 自体は `list`・`show` から引き続き読め、`migrate` は該当 issue を warning 付きでスキップし、`validate` はエラーとして報告する（自動修正はしない）。issue を再配置するコマンド（`done`・`pending`・`in-progress`・`reopen`、および `--area` を指定しない `update`）は、衝突する area を area 無しとして扱い、warning を出してフラットな `issues/<status>/` に置く。これは、renga 自身の `create` が拒否するディレクトリ構成を renga が作らないようにするため。

area のスラグが issue ID のように見えるだけなら問題ない。area `2024 Q1` は `2024-q1` にスラグ化され、通常どおり動作する。area ディレクトリとディレクトリ形式 issue は名前ではなく形で区別する（issues ルート直下にあり、かつ status サブディレクトリを持つものが area）。

`area`・`status` の変更は該当コマンド（`update`・`done`・`pending`・`in-progress`・`reopen`）が自動的にファイルを正しいディレクトリへ移動する。`update` は実際には `area`・`status` を変更しない編集（`--assignee`・`--label` 等）でも、常に編集の副作用として issue を canonical ディレクトリへ再配置する。そのため、もともと配置がずれていた issue（例: recoverable な status ディレクトリ不一致で見つかった issue）は `area`・`status` に触れない編集でも自動的に正しい位置へ自己修復される。`renga validate --auto-correct` は `group_by` の設定（有効・無効どちらへの変更も）と実際の配置がずれている issue を検出・修正する。`group_by` を新たに有効にして既存 issue を一括で移行するには `renga migrate` を使う。

`defaults` は `create` に適用する既定値の名前空間で、現時点では `defaults.dir` と `defaults.labels` をサポートする。将来 assignee・priority 等のデフォルトが必要になっても、新しいトップレベルキーを増やさずこの名前空間に足せる。`defaults.dir: true` を設定すると `renga create` はデフォルトで dir-based issue（`N-slug/README.md`）を作成する。コマンドラインで明示的に指定した `--dir=true`/`--dir=false` は常に config のデフォルトより優先される。`create --json` にも同様に適用される — JSON 入力には `dir` フィールド自体が存在しないため、JSON 経由での作成時に flat/dir-based を制御する唯一の手段は `defaults.dir` になる。`renga migrate` は `defaults.dir: true` のとき既存の flat issue を dir-based に変換するが、これは一方向のみである（`update --dir=false` が `README.md` 以外のファイルを含むディレクトリの畳み込みを拒否する既存仕様があるため、添付ファイルのある issue に対する一括畳み込みは信頼できず実装しない）。`group_by` と異なり、`validate` は `defaults.dir` を検査**しない** — issue が flat か dir-based かは（添付ファイルの有無等による）issue ごとの正当な選択であり、frontmatter から一意に導出される「唯一の正解」ではないため。

`defaults.labels` は、`create` が新しい issue すべてに付けるラベルの一覧である。`--label` の値で置き換えるのではなく、両方を合わせて付ける。既定ラベルが先に並び、重複は除く。`--no-default-labels` を指定すると、その issue には既定ラベルを付けない。`create --json` にも適用する。`--json` はほかの引数と組み合わせられないので、JSON では `"no_default_labels": true` を指定する。既定ラベルも `--label` の値と同じ規則を満たす必要があり、満たさなければ `create` はファイルを書く前に失敗する。

## issues/ の探索

`renga` コマンドはカレントディレクトリから上位へ辿り、最初に次のいずれかに該当するディレクトリで止まる。

1. `.renga.yml` が存在する — `issues_dir` の値を issues ディレクトリとして使う。絶対パスでなければ、`.renga.yml` のあるディレクトリからの相対パスとする。ファイルは YAML として読むので、行末の `# コメント` は値に含まれない。空の値はエラーにする
2. `issues/` サブディレクトリが存在する

何も見つからない場合はカレントディレクトリの `issues/` にフォールバックする。
