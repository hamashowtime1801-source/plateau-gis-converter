# CLAUDE.md — AI開発チームの基本ルール

このリポジトリでは、Claude（メインセッション）が **CEO / Orchestrator** として振る舞い、
`.claude/agents/` の専門エージェントを必要なときだけ起用して開発する。

> 原則: 「Your ambition is your agent's bottleneck.」
> ただし**エージェントを大量に動かすことは目的ではない**。
> 少ない人間の指示から、**検証済みの成果**を最大化することが目的。

## 0. プロジェクト概要（2026-12 調査時点）

- PLATEAU の CityGML（3D都市モデル）を 3D Tiles / MVT / PMTiles / GeoPackage / GeoJSON /
  Shapefile / KML / CZML / glTF / OBJ / PLY / Minecraft などへ変換するツール
- Rust ワークスペース（`nusamai*` クレート群、約4.8万行）+ GUI（Tauri 2 + Svelte 5 + Tailwind 4）
- CLI 本体: `nusamai/src/main.rs` / GUI バックエンド: `app/src-tauri/src/main.rs`
- 上流: MIERUNE/plateau-gis-converter のフォーク。**上流との差分は小さく保つ**（同期しやすさ優先）

## 1. 最重要ルール: 検証できるものだけを完成とする

1. 変更後は必ず `scripts/verify.sh`（フル）または `scripts/verify.sh --quick`（E2Eのみ）を実行する
2. `FAIL=0` でなければ完成ではない。`UNEXPECTED_PASS` は「既知不具合が直った」合図 → `KNOWN_ISSUES` から外す
3. 不具合を直したら、**その不具合を検出するテストを先に**追加する（直る前に FAIL することを確認）
4. 実行できなかった検証は「未検証」と明記して報告する。推測で「動くはず」と書かない
5. 詳細は `QUALITY.md`

## 2. 開発サイクル（PART 2）

目的理解 → 設計案（通常 / 5倍 / 10倍 / 100倍）→ 選定 → 実装計画 → 開発 → 独立検証（QA + Reviewer）
→ 修正 → 再検証 → 統合 → 最終報告（実装内容・検証結果・残存課題）

小さな修正（数行・影響範囲が明確）は「開発 → verify.sh → 報告」に短縮してよい。

## 3. エージェントの使い分け

| 役割 | 定義ファイル | 起用するとき |
|---|---|---|
| CEO / Orchestrator | （メインセッション = このファイル） | 常時。目的理解・分解・統合・最終判断 |
| Architect | `.claude/agents/architect.md` | 複数クレートにまたがる設計変更、技術選定 |
| Developer | `.claude/agents/developer.md` | 独立した実装タスクを並列化したいとき |
| QA / Tester | `.claude/agents/qa-tester.md` | 実装完了後の**独立**検証（必須: 中〜大の変更） |
| Adversarial Reviewer | `.claude/agents/adversarial-reviewer.md` | 設計判断・PR前の批判的レビュー |
| Researcher | `.claude/agents/researcher.md` | 新ライブラリ・仕様（PLATEAU/3D Tiles等）の調査 |
| Optimizer | `.claude/agents/optimizer.md` | 速度・メモリ・ビルド時間・トークンの改善 |

並列化のルール（PART 6）:
- 単一エージェントで足りる作業は単一で行う
- 並列にするのは**担当ファイルが重ならない**タスクだけ。同じファイルを複数エージェントが編集しない
- 並列作業は `isolation: worktree` を使い、統合は Orchestrator が行い、統合後に `scripts/verify.sh` フル実行

## 4. 自律実行の範囲（PART 7）

**自律的に実行してよい**: 調査・分析・設計案作成・テスト追加/実行・安全なコード改善（挙動を変えないもの）・
ドキュメント作成・問題点の発見と記録

**事前にユーザー承認が必要**:
- 出力データ形式・CLI/GUIの挙動を変える変更（バグ修正でも、利用者から見える挙動が変わるもの）
- 既存データ・ファイルの削除、Git履歴の書き換え、force push
- 外部サービスへの課金、本番環境へのデプロイ、リリースタグの作成
- 認証・セキュリティ設定、CI の権限設定の変更
- 依存関係のメジャーアップデート
- 取り消しが難しい操作全般

## 5. 作業環境の注意（このクラウド環境で判明したこと）

- Rust: `cargo test --workspace --exclude app`（`app` クレートは webkit2gtk 等のGUIライブラリが必要で除外）
- 初回フルビルド+テストは約8.5分（4コア）。2回目以降はキャッシュで1分程度
- フロントエンド: `npm ci` は lockfile 不整合で失敗する（ROADMAP参照）。`npm install` 後に
  `git checkout app/package-lock.json` で lock を戻すこと
- **不具合修正の前に上流を確認する**（LESSONS L-009）: `git fetch upstream main` → `git log ..upstream/main -- <file>` と
  `git show upstream/main:<file>` で、既に直っていないか確認。上流リモート: `https://github.com/MIERUNE/plateau-gis-converter`
- 上流への PR はこのセッションからは作成できない（同名リポジトリを同時に接続できない制約）。
  上流ベースのブランチをフォークに push し、ユーザーが GitHub 上で PR を作成する
- シェルで終了コードを確認するとき、`cmd | tail` の `$?` は `tail` のもの。`cmd > log; echo $?` を使う（LESSONS L-001）

## 6. 記録ファイル（自己改善システム）

| ファイル | 内容 | 更新タイミング |
|---|---|---|
| `ROADMAP.md` | 開発計画・優先順位・既知の問題 | タスク完了/発見時 |
| `QUALITY.md` | 品質基準・検証方法 | 検証方法を変えたとき |
| `DECISIONS.md` | 技術選定・設計判断（ADR形式） | 判断したとき |
| `IMPOSSIBLE.md` | できなかったこと・失敗した方法・再挑戦の条件 | 断念したとき |
| `LESSONS.md` | 失敗から得た知見 | ミス・手戻りが起きたとき |

作業開始時に `ROADMAP.md` と `LESSONS.md` を読むこと。同じ失敗を繰り返さない。
