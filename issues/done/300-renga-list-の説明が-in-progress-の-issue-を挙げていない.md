---
type: Issue
schema_version: 1
status: done
priority: medium
area: docs
labels: []
created_at: 2026-12-21T00:43:58+09:00
closed_at: 2026-12-21T00:43:58+09:00
---

# renga list の説明が in-progress の issue を挙げていない

renga list は、--status を付けないと open・pending・in-progress を出す（src/commands/list.rs の既定）。ところが README.md と README.ja.md の /renga list の行と、skills/renga/SKILL.md の手順は「open と pending」とだけ書いている。#295 のレビューで見つけた。
