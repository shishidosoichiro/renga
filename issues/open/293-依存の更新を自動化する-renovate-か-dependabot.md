---
type: Issue
schema_version: 1
status: open
priority: medium
area: ci
labels: []
---

# 依存の更新を自動化する（Renovate か Dependabot）

renga には依存を自動で更新する仕組みが無い。2026-12-18 に cargo update したとき、semver の範囲内の更新が 46 件たまっていた。yaml-edit 0.3.6 の挙動の変化でテストが1件落ちたように、更新が小さいうちに CI で確かめたい。Renovate と Dependabot のどちらにするか、Cargo.lock だけの更新と Cargo.toml の更新をどう分けるか、GitHub Actions の更新も含めるかを決める。
