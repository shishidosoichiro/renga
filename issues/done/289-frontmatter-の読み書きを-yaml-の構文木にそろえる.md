---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
closed_at: 2026-12-22T12:42:53+09:00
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


## 結論（2026-12-22）

子作業は終わったので close する。

1. #274: 読み込みは serde-saphyr に移した
2. #275: `validate` は status を YAML として判定する
3. `update` のタイトル・本文の書き換えは、構文木に移さない。frontmatter の部分を一文字も変えずに書き戻し、本文だけを組み立て直すからである。区切りの探し方も、読み込み・編集・`update` で同じ規則なので、経路によって読める・読めないがずれることはない

`edit_frontmatter` が区切りの探し方を `split_frontmatter` を使わずに自前で持っている件は、#311 に分けた。
