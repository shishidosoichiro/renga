---
type: Issue
schema_version: 1
status: done
priority: medium
area: agent
labels: []
created_at: 2026-12-21T00:21:41+09:00
closed_at: 2026-12-21T00:42:54+09:00
---

# AGENTS.md の doc コメントの規則を、公開 API ではなくモジュールの外から使う項目にそろえる

AGENTS.md のドキュメント更新ルールは「公開 struct / enum / fn → src/ の doc コメント（///）」としている。#286 でライブラリの公開は run だけになったので、この文のままだと対象が run 1 個に縮んだように読める。CONTRIBUTING.md の Code quality 節は「ほかのモジュールが使う項目（crate の中の pub・pub(crate)）にも doc コメントを書く」に直した。AGENTS.md も同じ言い方にそろえる。agent 設定の変更なので、宍戸さんの承認後に self-improve に渡す。
