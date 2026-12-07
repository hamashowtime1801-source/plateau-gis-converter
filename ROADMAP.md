# ROADMAP.md — 開発計画と優先順位

最終更新: 2026-12-03（上流 MIERUNE main ce7766d に同期）
優先度: P0 = データ損失・誤った成功報告 / P1 = 開発の再現性・検証能力 / P2 = 改善 / P3 = 将来構想

## 既知の問題（調査で発見・再現確認済み）

| ID | P | 内容 | 証拠 | 承認 |
|---|---|---|---|---|
| R-01 | ✅ 上流で修正済（#790/#819、同期で上流版を採用） | **GeoPackage 出力が未完結のまま CLI が終了する**。20回中19回 `-wal` が残り、7回は本体 `.gpkg` が 4KB（テーブル無し）。`.gpkg` だけコピーするとデータ消失。原因: `nusamai-gpkg/src/handler.rs:34` で WAL モードにしつつ、終了時に接続プールを `close()` していない（レース） | `verify.sh` の `content-gpkg-standalone` | 要（出力が変わる） |
| R-02 | ✅ 上流で修正済（#815、同期で上流版を採用） | **CLI が致命的エラーでも終了コード 0 を返す**。壊れた GML、glTF/OBJ で EPSG 未指定などで「失敗したのに成功扱い」。バッチ処理・CI から失敗を検知できない。原因: `nusamai/src/main.rs:402-411` がエラーをログ出力のみ。GUI 側（`app/src-tauri/src/main.rs:567-581`）は正しく扱っている | `e2e-err-truncated-gml-exitcode`, `e2e-err-gltf-no-epsg-exitcode` | 要（CLI挙動が変わる） |
| R-03 | ✅ 上流で解消（lockfile 整合。ただし R-14 のため `--legacy-peer-deps` が必要） | `app/package-lock.json` と `package.json` が不整合で `npm ci` が失敗（`picomatch@4.0.7` 欠落）。npm のバージョン差の可能性あり、要調査 | `npm ci` の EUSAGE | 不要（調査） |
| R-04 | 一部解消（clippy 警告0件: 上流 #822。toolchain 未固定と fmt 差分2ファイルは残存） | Rust ツールチェーン未固定（`rust-toolchain.toml` なし、CI は `stable`）。新しい rustfmt/clippy で7ファイル整形差分・clippy警告4件 | `rust-fmt`, `rust-clippy` | 要（CI変更） |
| R-05 | ✅ 上流で解消（現在の svelte-check エラー2件は R-14 由来の `vite.config.ts`） | `svelte-check` 型エラー2件（`app/src/lib/fetchCityGMLMetadata.ts:43-44`、catch の `e` が unknown） | `front-svelte-check` | 不要（挙動不変の修正） |
| R-06 | P2 | CLI と GUI でパイプライン組み立て処理が重複（`nusamai/src/main.rs` 412行 / `app/src-tauri/src/main.rs` 1394行）。R-02 のように片方だけ正しい状態が生まれる構造 | コード比較 | 要（設計変更） |
| R-07 | P2 | glTF/OBJ は平面直角座標系（EPSG:6669-6687等）必須だが、CLI のデフォルト EPSG は 4979 のため、指定なしでは必ず失敗する。デフォルトの自動選択 or `--help` での明示が望ましい | `e2e-err-gltf-no-epsg-exitcode` のログ | 要（UX変更） |
| R-08 | P1 | GUI（Tauri）の自動テストがない。現状 vitest 20件（メッシュコード等の純粋関数のみ） | — | 不要（テスト追加） |
| R-10 | ✅ 修正済 | **0バイトの .gml で無限ループ**（CPU 99%、Ctrl-C でも止まらず kill -9 が必要）。原因: `nusamai-citygml/src/parser.rs` の `start_root` が EOF を無視してループ。要素のないファイル（空・宣言のみ・コメントのみ）すべてが該当。EOF で `SchemaViolation("No root element found")` を返すよう修正。GUI も同じパーサを通る | QA 2026-12-03、`e2e-err-empty-file-hang` | 要（挙動変更） |
| R-11 | P3 | 存在しない明示パスを正常ファイルと一緒に渡すと WARN を出して続行し rc=0。glob と同じ扱い。仕様として妥当か要判断 | QA 2026-12-03 | 要（仕様判断） |
| R-12 | ✅ 調査完了 | rename 機能は仕様どおり動作。サンプル `nusamai/tests/rules.json` のキーに名前空間が無く（`name` → 正しくは `gml:name` / `*:name`、マニュアル `docs/manual/use_gui.md:354-421`）何にも一致していなかった。サンプルを修正し、rename が効くことを検証するテストを追加。**残課題 R-13** | 調査担当 2026-12-03 | 不要（テスト資材） |
| R-13 | ✅ 修正済 | どの属性にも一致しない rename ルールに警告（`log::warn!`）を出すようにした（終了コードは変えない）。名前空間なしキーで同名の属性があれば「`*:name` または `gml:name` のつもりでは？」と提案。`gen:genericAttribute` の中身（名前空間なし・スキーマに現れない）を狙うルールは誤警告を避けるため警告しない。テスト: `attrname.rs` ユニット3件 + `run_cmd.rs` CLI 1件（実装前に FAIL を確認）。上流向けブランチ `claude/upstream-warn-unmatched-rename`（PR はユーザーが作成） | R-12 調査 | 承認済 2026-12-07 |
| R-14 | ✅ フォークで修正（vite ^6 + `--prefer-dedupe`）。上流向けブランチ `claude/upstream-fix-vite6` 用意済み | **上流でフロントエンドの依存関係がインストールできない**。上流 #795（Dependabot、説明は postcss 等の更新）が vite を 6→8 にメジャー更新し、`@sveltejs/vite-plugin-svelte@5.1.0`（vite ^6 まで）と peer 競合。`npm ci`/`npm install` が ERESOLVE で失敗。`--legacy-peer-deps` なら vitest・eslint・build は成功、svelte-check は `vite.config.ts` で型エラー2件。上流 CI はフロントを検証していないため未検知の可能性 | 2026-12-03 同期時 | 要（上流へ報告 or 依存更新） |
| R-09 | P2 | ソース内 `unwrap()` 約360箇所、TODO/FIXME 約130箇所。CLI `--schema` 書き込みも `unwrap()`（`main.rs:371`） | grep | 不要（調査） |

## 実装計画（推奨順）

### フェーズ1: 検証ループの確立 ✅（今回完了）
- [x] `scripts/verify.sh`（Rust/フロント/E2E 全12形式・中身検証・異常系・既知不具合のベースライン管理）
- [x] AIチーム定義（`.claude/agents/`）と記録ファイル群
- [x] `verify.sh --quick` を GitHub Actions に追加（`.github/workflows/verify-e2e.yml`、2026-12-03 承認済み）

### フェーズ2: P0 修正 ✅（2026-12-03 承認・完了）
- [x] R-02 CLI 終了コード修正（`main` が pipeline の Fatal/panic/cancel を `ExitCode::FAILURE` に反映）
- [x] R-01 GeoPackage: 接続プールを1本に制限し、commit 後に `close()`（D-005）。GUI も同じ sink を使うため同時に修正される（GUI 実機は未検証: X-01）
- [x] 上流確認: R-01/R-02 は上流で修正済み（#790/#819、#815）→ 還元不要
- [x] R-10 と rules.json を上流ベースのブランチ `claude/upstream-fix-empty-input` で修正・検証（上流 ce7766d 上で 218テスト合格、修正なしで新規テストが FAIL することを確認）
- [ ] ユーザーが GitHub 上で上流へ PR を作成（このセッションからは作成不可）

### フェーズ2.5: フォークを上流に追従させる ✅（2026-12-03 承認・完了）
- [x] フォークは上流から39コミット遅れ（2026-12-03 時点）。R-01/R-02 は上流で修正済みで、本フォークの修正と衝突する。
  上流 main を取り込み、本フォーク独自の変更（AIチーム基盤・verify.sh・R-10）だけを残す。
  → 開発ブランチに上流 main をマージ。衝突3ファイル（R-01/R-02）は上流版を採用。フォーク独自の回帰テストが上流実装でも全件合格（221 tests、verify PASS=30）。フォークの main を上流 main へ fast-forward

### フェーズ3: 再現性と開発基盤
- [ ] R-03 lockfile 再生成（npm バージョンを `engines`/`.nvmrc` で固定）
- [ ] R-04 `rust-toolchain.toml` 導入 + `cargo fmt`/clippy 修正（上流と揃える）
- [ ] R-05 型エラー修正
- [ ] R-08 GUI テスト: Vite dev サーバ + Tauri API モックで Playwright（スクリーンショット証拠）

### フェーズ4: 10倍改善（ADR を書いてから着手）
- [ ] R-06 CLI/GUI の共通「変換ジョブ API」抽出 → 3つ目の入口（Web/WASM・HTTP API）を安く作れる土台
- [ ] 回帰ゴールデンテスト: 全 `tests/data` × 全形式の出力ハッシュ/統計（地物数・bbox）をスナップショット化
- [ ] 性能ベンチマーク（大規模データ: 東京23区相当）を定点観測し、劣化を自動検知

### フェーズ5: 100倍の構想（調査段階・承認前提）
- ブラウザ完結版（Rust → WASM）: インストール不要で変換。誰でも使える範囲を桁違いに広げる
- 「変換 as a Service」: 自治体の PLATEAU 更新を検知 → 自動変換 → タイル配信までのパイプライン
- 自律メンテナンス: 上流リリース・PLATEAU 仕様（i-UR）更新を Researcher が定期監視し、差分対応の PR 案を自動作成
