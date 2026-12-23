---
type: Issue
schema_version: 1
status: done
priority: high
area: core
labels: [found_at:0.20.0]
created_at: 2026-12-23T16:39:24+09:00
closed_at: 2026-12-23T16:50:13+09:00
---

# 大文字小文字を区別しないファイルシステムで、update が issue ファイルを消す

macOS の APFS のように大文字小文字を区別しないファイルシステムで、`renga update` が成功と表示したまま issue ファイルを消す。

## 再現

```sh
printf 'group_by: [area]\n' > .renga.yml
mkdir -p issues/Core/open
# area: core の issue を issues/Core/open/2-upper.md に置く
renga update 2 --priority high   # exit 0、パスを表示する
find issues -name '2-*'          # 何も無い
```

## 原因

`src/store/write.rs` の `relocate_issue` は、移動先と移動元が同じかどうかをパスの文字列で比べる。`issues/core/open/2-upper.md` と `issues/Core/open/2-upper.md` は同じファイルなのに「違う」と判断し、一時ファイルを移動先へ rename した後、移動元（＝同じファイル）を消す。

## 方針

同じファイルかどうかはファイルの実体で判定する（`same-file` クレート。walkdir 経由ですでに依存に入っている）。

