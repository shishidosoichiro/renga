---
type: Issue
schema_version: 1
status: done
priority: high
area: core
labels: [found_at:0.20.0]
created_at: 2026-12-23T16:39:25+09:00
closed_at: 2026-12-23T17:21:33+09:00
---

# 状態の遷移は、frontmatter を編集・解析できないときにファイルを動かさずエラーにする

`done`・`pending`・`in-progress`・`reopen` は、frontmatter を YAML として編集できないとき、警告だけ出してファイルを動かす（#232 の判断）。さらに、編集はできても型として読めないとき（`priority: urgent` など）は、警告も出さずに area の階層の外へ動かす。

## 再現

- `group_by: [area]` で `issues/core/open/1-x.md` の `priority` を `urgent` にして `renga done 1` → 警告なしで `issues/done/1-x.md` へ移る。frontmatter は `area: core` のまま
- 重複キーのある issue で `renga done N` → 警告だけ出て `done/` へ移るが、frontmatter は `status: open` のまま。`validate --auto-correct` が `open/` へ戻す
- frontmatter の無いファイル・BOM 付きのファイルで `renga done N` → 警告もなく移る

## 方針（宍戸さんが決定、2026-12-23）

#232 の判断を覆す。frontmatter を編集できない、または編集後に issue として読めないときは、ファイルを動かさず、理由を添えてエラー（exit 1）にする。spec.md・spec.ja.md の該当の記述も直す。

