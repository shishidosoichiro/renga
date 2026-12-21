---
type: Issue
schema_version: 1
status: open
priority: medium
area: core
labels: []
---

# frontmatter の読み書きを YAML の構文木にそろえる

## 問題

frontmatter の扱いが、いくつかの流儀に分かれている。

- 読み込み: serde-saphyr（#274 で deprecated の serde_yaml から移した。yaml-edit で読むかは、この issue で決める）
- 書き込み: yaml-edit の lossless 構文木（#269 で移行）
- `validate`: status を行頭の文字列で探している（#275）
- `update` のタイトル・本文の書き換え: frontmatter と本文を文字列で組み立て直している

流儀が分かれていると、同じ frontmatter を、ある経路では読めて別の経路では読めない、ということが起こる。#272 や #269 はこの種のずれから生じた。

## 進め方（案）

この issue は、個別の issue をまとめる親として使う。

1. #274: 読み込みの移行先を決める（yaml-edit で読むか、保守されている serde 互換のライブラリか）
2. #275: `validate` を YAML として判定する
3. `update` の本文の書き換えも、frontmatter の部分を構文木から書き出す形にそろえる

## 関連

- #285（reopen が辿る順番に頼っている件）は YAML ではないが、同じく「暗黙の前提」を減らす作業として近い

