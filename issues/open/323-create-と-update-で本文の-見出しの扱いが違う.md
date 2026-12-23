---
type: Issue
schema_version: 1
status: open
priority: medium
area: core
labels: []
created_at: 2026-12-23T13:27:25+09:00
---

# create と update で本文の # 見出しの扱いが違う

`renga create "Real" --body $'# Other\n\nx'` は成功し、本文に `# Real` と `# Other` の両方が残る（タイトルは Real）。`renga update` の `--body` は、本文の `# ` 見出しをタイトルとして扱う。2つのコマンドで、本文の見出しの意味が違う。

spec にはどちらの決まりも無い。どちらに揃えるかを決める。

#320 のレビューで見つかった。

