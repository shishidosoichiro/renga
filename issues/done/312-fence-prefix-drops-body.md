---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_at:0.20.0, fixed_at:0.20.0]
created_at: 2026-12-22T15:25:20+09:00
closed_at: 2026-12-22T15:33:15+09:00
---

# update でタイトルや本文を変えると、---- の行で閉じた frontmatter の後ろの本文が消える


## 再現

```sh
printf -- '---\ntype: Issue\nschema_version: 1\nstatus: open\npriority: medium\n----\n\n# Old\n\nbody text\n' > issues/open/1-x.md
renga update 1 New Title
```

`issues/open/1-x.md` は次のようになり、`body text` が消える。

```
---
type: Issue
schema_version: 1
status: open
priority: medium
---

# New Title
```

## 原因

`split_frontmatter`（`src/domain/frontmatter.rs`）は、`\n---\n` が見つからないと `\n---` で閉じる行を探す。これは閉じる `---` の後に改行が無いファイルのための規則だが、`----` や `--- x` のように `---` で始まるだけの行も閉じる行とみなし、本文を空として返す。

- `update` のタイトル・本文の書き換えは、この空の本文から組み立て直して書くので、元の本文が消える
- `show`・`list` も本文やタイトルを空として読む

frontmatter のフィールドの編集（`edit_frontmatter`）は閉じる行の後ろを丸ごと書き戻すので、本文は消えない（#311 で同じ規則を使うようにした）。

## 直し方（案）

閉じる行は、`---` だけの行（直後が改行かファイルの終わり）に限る。そうでない行は frontmatter の中身として扱い続け、閉じる行が無ければ `None` を返す。`update` は "no frontmatter" で止まるので、本文は消えない。
