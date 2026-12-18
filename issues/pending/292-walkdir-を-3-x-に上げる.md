---
type: Issue
schema_version: 1
status: pending
priority: medium
area: core
labels: []
started_at: 2026-12-18T23:22:20+09:00
---

# walkdir を 3.x に上げる

walkdir 2.5.1 の次のメジャー版 3.1.1 が出ている（cargo update --dry-run --verbose で確認、2026-12-18）。API の変更点を確かめ、issue の探索（all_issues・find_issue など）が同じに動くことをテストで確かめて上げる。

## 経過

- 2026-12-19: walkdir 3.1.1 に上げると、ビルド・テスト（unit 109、integration 235）・clippy は通った。renga が使う API（`sort_by_file_name`・`file_type()`・`min_depth`）は 2 と同じに動く
- それでも上げるのを待つことにした。理由は次のとおり
  - 3.0.0（2026-12-07）は TOCTOU 対策のための全面的な書き直しで、3.1.1 でも初期の不具合（windows-sys の依存の制約）を直している
  - 作者は、対応プラットフォームが std ほど良くないかもしれないと書いている
  - renga が得るものは小さい
- 3.x の次のパッチが出て落ち着いたら（目安 2027 年1月中旬）、もう一度上げる。Renovate（#293）を入れれば、その PR で CI を確かめられる
- 待つあいだの扱い: Renovate（#293）を入れると、最初の実行で walkdir 3 の PR が出る。その PR は閉じずに置き、CI の結果を見る。マージせずに閉じると、Renovate は 3.x を二度と提案しなくなる
- 作者の注意の出典: walkdir の CHANGELOG.md の 3.0.0 の節（https://github.com/BurntSushi/walkdir/blob/master/CHANGELOG.md）
