---
type: Issue
schema_version: 1
status: open
priority: medium
area: core
labels: []
created_at: 2026-12-19T00:31:57+09:00
---

# issues/README.md に in-progress の issue を載せるか決める

src/readme.rs は Status::Open と Status::Pending だけを索引に載せる。そのため issue を in-progress にすると、issues/README.md から消える。見出しは「Open issues and decisions」なので意図した設計かもしれないが、作業中の issue が索引から見えなくなる。載せるかどうかを決め、決めたことを spec に書く。（#293 のレビューで見つけた）
