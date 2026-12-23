---
type: Issue
schema_version: 1
status: done
priority: high
area: cli
labels: [found_at:0.20.0]
created_at: 2026-12-23T16:39:24+09:00
closed_at: 2026-12-23T16:59:07+09:00
---

# create --id が +5 や 007 を受け付け、見えない issue やゼロ埋めの ID を作る

`renga create --id` は値を `u64` として確かめた後、元の文字列をそのままファイル名に使う。

## 再現

- `renga create --id +5 Hello` → `open/+5-hello.md` ができ、成功する。`list` に出ず、`show 5` は not found になる
- `renga create --id 007 Seven` → `007-seven.md` ができる。spec は新規作成をゼロ埋めなしと定めている

## 方針

`--id` は解析した数値からファイル名を作る。ASCII の数字以外（`+` など）は拒む。ID の解析を1か所にまとめる作業は、作り直しの issue で扱う。

