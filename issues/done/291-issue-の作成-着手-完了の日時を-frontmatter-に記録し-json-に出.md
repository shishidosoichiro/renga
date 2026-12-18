---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: []
---

# issue の作成・着手・完了の日時を frontmatter に記録し JSON に出す

issue が作業中に増え続けるプロジェクトでは、進捗率（完了 ÷ 全体）が動かず、作業の進み方が見えない。範囲の増加と作業の進み方を分けて見るため、流入と流出・作業中の経過日数・サイクルタイム・すり抜け率を計算したい。それには issue ごとの作成・着手・完了の日時が要る。

## 決めたこと

- 欄は frontmatter の created_at / started_at / closed_at。値は RFC 3339 の秒単位で、システムの時差を付ける
- 値は1回分だけ持つ。started_at は最初の着手を残す。closed_at は最後の done で書き、done でなくなったら消す
- 既存の issue は埋めない（欄が無ければ不明）。renga は git に依存しない
- list --json と show --json に出す。日時の絞り込みは足さない
