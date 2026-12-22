---
type: Issue
schema_version: 1
status: done
priority: medium
area: agent
labels: []
created_at: 2026-12-22T20:05:33+09:00
closed_at: 2026-12-22T21:20:39+09:00
---

# fixed_at をリリースのときに付ける運用にする

## 問題

AGENTS.md の「バグ issue のラベル規約」は、`fixed_at:X.Y.Z` を「修正されたバージョン」とし、「クローズ時に付ける」と定めている。しかし close の時点では次の版の番号が決まっていない（パッチか minor かは、リリースに何が入るかで決まる）。

そのため、最新のタグを付ける誤りが起きている。

- #312: v0.20.0 の後に直したのに `fixed_at:0.20.0` を付けた（外した。retro #316）
- #168: v0.12.0 で直ったのに `fixed_at:0.11.0` になっている

## 提案

`fixed_at` は close の時点では付けず、リリースのときに付ける。`/release` スキルの手順9（今回のリリースで対応した issue を確かめる）で、前のタグから後に close したバグ issue に、そのリリースの版を付ける。

## 完了条件

- AGENTS.md のラベル規約と、`.claude/skills/commit/SKILL.md`・`.claude/rules/issue-management.md` など同じ規約を書いている箇所が、「リリースのときに付ける」になっている
- `/release` スキル（Codex 版を含む）の手順に、`fixed_at` を付ける工程がある
- #168 の `fixed_at` を `0.12.0` に直す
