---
type: Issue
schema_version: 1
status: done
priority: medium
area: core
labels: [found_at:0.20.0]
created_at: 2026-12-22T19:52:49+09:00
closed_at: 2026-12-22T20:02:01+09:00
---

# 開きの直後に --- 行がある frontmatter を、読み込みはキーありと読み、編集は空とみなす

## 再現

```sh
printf -- '---\n---\nstatus: open\npriority: medium\n---\n\n# T\n' > issues/open/2-t.md
renga list            # open として出る
renga done 2          # warning: frontmatter has no keys to edit; ... と出て、frontmatter を変えずに done/ へ移す
renga validate        # status directory mismatch
```

## 原因

開きの `---` 行の直後にもう1つ `---` 行がある frontmatter を、経路によって違うものとして扱っている。

- `split_frontmatter` は閉じる行の前に改行を求めるので、直後の `---` を閉じる行とみなさない。frontmatter は `---\nstatus: open\npriority: medium` になり、YAML の文書開始マーカーの付いた mapping として読める
- `edit_frontmatter` は、開きの直後の `---` 行を「空の frontmatter」とみなし、`frontmatter has no keys to edit` で止まる

その結果、`list` や `show` は open と読むのに、`done` などは frontmatter を書き換えられず、ファイルだけを移す。

## 直し方（案）

規則を `split_frontmatter` だけに置く。`edit_frontmatter` は先に `split_frontmatter` を呼び、`None` のときだけ「開きの直後が `---` 行なら no keys、それ以外は no closing line」と理由を分ける。直後の `---` を文書開始マーカーとして読めるなら、編集もできるようにする（yaml-edit がマーカーを保てるかは確かめる）。
