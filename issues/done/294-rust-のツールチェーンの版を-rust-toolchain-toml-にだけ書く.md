---
type: Issue
schema_version: 1
status: done
priority: medium
area: ci
labels: []
created_at: 2026-12-19T00:31:57+09:00
closed_at: 2026-12-20T21:27:01+09:00
---

# Rust のツールチェーンの版を rust-toolchain.toml にだけ書く

Rust の版（1.95.0）が rust-toolchain.toml のほかに .github/workflows/ci.yml・release.yml の toolchain: と CONTRIBUTING.md にも書いてある。Renovate（#293）のツールチェーンの PR は rust-toolchain.toml しか更新しないので、ほかの場所が古いまま残る。workflow から版の指定をなくして rust-toolchain.toml を唯一の源にするか、Renovate の customManagers で workflow の版も追うかを決める。
