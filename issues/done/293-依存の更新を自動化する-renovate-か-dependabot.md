---
type: Issue
schema_version: 1
status: done
priority: medium
area: ci
labels: []
started_at: 2026-12-19T00:26:29+09:00
closed_at: 2026-12-20T20:57:50+09:00
---


# 依存の更新を Renovate で自動化する

renga には依存を自動で更新する仕組みが無い。2026-12-18 に cargo update したとき、semver の範囲内の更新が 46 件たまっていた。yaml-edit 0.3.6 の挙動の変化でテストが1件落ちたように、更新が小さいうちに CI で確かめたい。Renovate と Dependabot のどちらにするか、Cargo.lock だけの更新と Cargo.toml の更新をどう分けるか、GitHub Actions の更新も含めるかを決める。

## 決めたこと（2026-12-19）

- Renovate を使う。Dependabot は Cargo の範囲内の更新でも Cargo.toml の下限を上げがちで、ライブラリの利用者に必要以上の新しい版を求める。Renovate は Cargo.lock だけを `cargo update` で更新できる（lockFileMaintenance）
- 設定は `.github/renovate.json`。rust-lang/renovate の preset（default = actions + lockfile + base）の要点を、外部の preset に頼らずに写した
  - Cargo.lock は週に1回、1つの PR で更新する。範囲内の Rust の更新は個別の PR を出さない
  - breaking な更新、安定版のツールチェーン、GitHub Actions（ダイジェストに固定）は PR を出す
  - config:recommended は依存の更新を `fix(deps):` にして CHANGELOG に載せてしまうので、cargo の更新は `chore(deps):` にした
- Dependency Dashboard は GitHub の issue として作られる。Renovate が管理する1件だけなので、そのまま使う
- 手元で renovate-config-validator は動かせなかった（npx で取ってきて動かす操作が auto mode で止められた）。JSON の構文と、スキーマ・preset との照合だけを確かめた

## 残作業（宍戸さん）

- Mend の Renovate GitHub App を renga のリポジトリに入れる
- 脆弱性の修正をすぐ PR にするなら、GitHub のリポジトリ設定で Dependency graph と Dependabot alerts を有効にし、App に alerts の read 権限を与える。範囲内の脆弱性修正は、週一の lockfile の PR を待つことになるかもしれない（vulnerabilityAlerts と enabled: false の組み合わせの挙動は確かめていない）
- 最初の実行の結果（Dashboard、lockfile の PR、walkdir 3 の PR）を確かめてから close する

## 結果（2026-12-20）

- App を入れた（Mend の Select Mode は Scan and Alert。Scan Only は Renovate を silent にして PR を出さない）。Dependabot alerts も有効にした
- 最初の実行で Dependency Dashboard（GitHub #3）と次の PR が出た。どちらも CI は通った
  - GitHub #1: rust-toolchain.toml を 1.100.1 に上げる
  - GitHub #2: walkdir 3。#292 のとおり閉じずに置く
- Dashboard を見ると、lockfile の PR は1時間あたりの PR 数の上限で待っている。GitHub Actions は、メジャー版以外とメジャー版の2つの PR に分かれ、スケジュール待ちになっている
- Renovate はワークフローの `rust 1.95.0` も検出し、GitHub Actions の PR で上げる。rust-toolchain.toml の PR とは別の PR になるので、両方を入れるまで版が食い違う（#294）
- App が Dependabot alerts を読む権限を持つかは確かめていない
