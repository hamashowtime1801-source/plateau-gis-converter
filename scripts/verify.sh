#!/usr/bin/env bash
# =============================================================================
# verify.sh — AI開発チーム共通の「検証ループ」
#
# 「検証できるものだけを完成とする」(QUALITY.md) を機械的に実行するスクリプト。
# すべての変更は、このスクリプトが通ることを最低条件とする。
#
# 使い方:
#   scripts/verify.sh            # 全部 (Rustテスト + clippy + フロント + E2E)
#   scripts/verify.sh --quick    # E2Eスモークのみ (リリースビルド済みなら数秒)
#   scripts/verify.sh --e2e-only # 同上
#
# 結果は verify-report/ に保存される (ログ・出力ファイル・サマリ)。
# 既知の不具合は KNOWN_FAIL として表示し、全体の失敗にはしない
# (直したら KNOWN_ISSUES から外すこと。外し忘れると「直ったのに気付かない」ので
#  既知不具合が PASS したら UNEXPECTED_PASS として知らせる)。
# =============================================================================
set -u
cd "$(dirname "$0")/.."
ROOT=$(pwd)
REPORT="$ROOT/verify-report"
OUT="$REPORT/out"
rm -rf "$REPORT"; mkdir -p "$OUT"
SUMMARY="$REPORT/summary.txt"
: > "$SUMMARY"

MODE="${1:-full}"
PASS=0; FAIL=0; KNOWN=0

# 既知の不具合 (ROADMAP.md / LESSONS.md と対応)。修正したらここから消す。
KNOWN_ISSUES=" rust-clippy rust-fmt front-svelte-check e2e-err-empty-file-hang "

record() { # name status detail
  local name=$1 status=$2 detail=${3:-}
  if [[ "$KNOWN_ISSUES" == *" $name "* ]]; then
    if [[ $status == PASS ]]; then status=UNEXPECTED_PASS; FAIL=$((FAIL+1))
    else status=KNOWN_FAIL; KNOWN=$((KNOWN+1)); fi
  elif [[ $status == PASS ]]; then PASS=$((PASS+1))
  else FAIL=$((FAIL+1)); fi
  printf "%-16s %-40s %s\n" "$status" "$name" "$detail" | tee -a "$SUMMARY"
}

run_step() { # name command...
  local name=$1; shift
  if "$@" > "$REPORT/$name.log" 2>&1; then record "$name" PASS
  else record "$name" FAIL "see verify-report/$name.log"; fi
}

# ---------------------------------------------------------------- Rust / Front
if [[ $MODE == full ]]; then
  echo "== [1/3] Rust tests (Tauri app crate excluded: needs GUI libs)"
  run_step rust-test cargo test --workspace --exclude app --no-fail-fast
  # 既存の違反はファイル単位でベースライン化する。
  # 既知リストの外のファイルで違反が出たら、既知の項目でも新規 FAIL として扱う (LESSONS L-006)。
  cargo clippy --workspace --exclude app > "$REPORT/rust-clippy.log" 2>&1
  lint_files() { grep -E "$2" "$1" | sed -E "$3" | grep -v '^/rustc' | sort -u; }
  check_baseline() { # name log grep-pattern sed-expr baseline-files...
    local name=$1 log=$2 pat=$3 sx=$4; shift 4
    local found new
    found=$(lint_files "$log" "$pat" "$sx")
    new=$(comm -23 <(echo "$found" | grep -v '^$') <(printf '%s\n' "$@" | sort -u))
    if [[ -n "$new" ]]; then record "$name-new" FAIL "new violations in: $(echo $new)"; else record "$name-new" PASS; fi
    if [[ -n "$found" ]]; then record "$name" FAIL "$(echo "$found" | wc -l) files (baseline)"; else record "$name" PASS; fi
  }
  check_baseline rust-clippy "$REPORT/rust-clippy.log" '^\s+--> ' 's|.*--> ||; s|:.*||' \
    nusamai-plateau/src/appearance.rs nusamai/src/sink/cesiumtiles/mod.rs \
    nusamai/src/sink/mvt/mod.rs nusamai/src/sink/obj/mod.rs
  cargo fmt --all -- --check > "$REPORT/rust-fmt.log" 2>&1
  check_baseline rust-fmt "$REPORT/rust-fmt.log" '^Diff in ' "s|^Diff in $ROOT/||; s|:.*||" \
    nusamai/src/sink/cesiumtiles/mod.rs nusamai/src/sink/cesiumtiles/tiling/tree.rs \
    nusamai/src/sink/obj/mod.rs nusamai/src/source/mod.rs nusamai/src/transformer/transform/mod.rs

  echo "== [2/3] Frontend"
  if [[ ! -d app/node_modules ]]; then
    (cd app && npm install --no-audit --no-fund) > "$REPORT/npm-install.log" 2>&1
    git checkout -- app/package-lock.json 2>/dev/null  # lockを勝手に書き換えない
  fi
  run_step front-vitest bash -c "cd app && npx vitest run"
  run_step front-svelte-check bash -c "cd app && npm run check"
  run_step front-eslint bash -c "cd app && npx eslint ."
  run_step front-build bash -c "cd app && npm run build"
fi

# ---------------------------------------------------------------- E2E (CLI)
echo "== [3/3] E2E: 実データを全形式に変換して中身を検証"
cargo build --release -p nusamai > "$REPORT/build-cli.log" 2>&1 || { record build-cli FAIL; }
BIN="$ROOT/target/release/nusamai"
IN="$ROOT/nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml"

convert() { # name sink output [extra args]
  local name=$1 sink=$2 out=$3; shift 3
  "$BIN" "$IN" --sink "$sink" --output "$out" "$@" > "$REPORT/$name.log" 2>&1
  local rc=$?
  if [[ $rc -ne 0 ]]; then record "$name" FAIL "exit=$rc"; return; fi
  if [[ ! -s "$out" && -z "$(ls -A "$out" 2>/dev/null)" ]]; then
    record "$name" FAIL "exit=0 but no output"; return; fi
  record "$name" PASS "$(du -sh --apparent-size "$out" | cut -f1)"
}

convert e2e-3dtiles   3dtiles   "$OUT/3dtiles"
convert e2e-gpkg      gpkg      "$OUT/out.gpkg"
convert e2e-mvt       mvt       "$OUT/mvt"
convert e2e-pmtiles   pmtiles   "$OUT/out.pmtiles"
convert e2e-geojson   geojson   "$OUT/geojson"
convert e2e-czml      czml      "$OUT/out.czml"
convert e2e-kml       kml       "$OUT/out.kml"
convert e2e-ply       ply       "$OUT/out.ply"
convert e2e-shapefile shapefile "$OUT/shp"
convert e2e-minecraft minecraft "$OUT/minecraft"
convert e2e-gltf      gltf      "$OUT/gltf" --epsg 6677
convert e2e-obj       obj       "$OUT/obj"  --epsg 6677

# 中身の検証 (ファイルがあるだけでは合格にしない)
check() { local name=$1; shift; if "$@" > "$REPORT/$name.log" 2>&1; then record "$name" PASS "$(tail -1 "$REPORT/$name.log")"; else record "$name" FAIL "see log"; fi; }
check content-geojson python3 -I -c "
import json,glob,sys
fs=glob.glob(sys.argv[1]+'/*.geojson'); n=sum(len(json.load(open(f))['features']) for f in fs)
assert n>0; print(f'{n} features in {len(fs)} files')" "$OUT/geojson"
# GeoPackage: 変換終了時点で単体ファイルとして完結しているか。
# -wal/-shm が残ると、.gpkg だけコピーした利用者はデータを失う。
# 注意1: 元ファイルを sqlite で開くと WAL が書き戻され問題が隠れる → 先に判定する。
# 注意2: 発生はタイミング依存 (2026-12 調査で 20回中19回) → 5回試して1回でも残れば失敗。
GPKG_PY="
import sqlite3,sys
c=sqlite3.connect(sys.argv[1]); r=dict((t,c.execute(f'select count(*) from \"{t}\"').fetchone()[0]) for (t,) in c.execute('select table_name from gpkg_contents'))
assert r.get('bldg:Building',0)>0, r; print(f'bldg:Building={r[\"bldg:Building\"]} rows, {len(r)} tables')"
# 入力は競合が起きやすい複数ファイル (川崎 urf 9件) を8並列で80回。
# 建物1ファイルでは不十分な修正でも 50回中0回しか再現しなかった (QA 2026-12-03)。
GPKG_MULTI="$ROOT/nusamai-plateau/tests/data/kawasaki-shi/udx/urf/*.gml"
gpkg_one() { # dir
  local d=$1
  mkdir -p "$d/copy"
  "$BIN" "$GPKG_MULTI" --sink gpkg --output "$d/r.gpkg" >/dev/null 2>&1 || { echo bad; return; }
  if [[ -e "$d/r.gpkg-wal" || -e "$d/r.gpkg-shm" ]]; then echo bad; return; fi
  cp "$d/r.gpkg" "$d/copy/"   # 利用者と同じく .gpkg だけをコピーして開く
  python3 -I -c "
import sqlite3,sys
c=sqlite3.connect(sys.argv[1]); n=sum(c.execute(f'select count(*) from \"{t}\"').fetchone()[0] for (t,) in c.execute('select table_name from gpkg_contents'))
assert n>0" "$d/copy/r.gpkg" >/dev/null 2>&1 && echo ok || echo bad
}
export -f gpkg_one; export BIN GPKG_MULTI
gpkg_standalone() {
  local base="$OUT/gpkg-repeat"; rm -rf "$base"
  local bad
  bad=$(seq 1 80 | xargs -P 8 -I{} bash -c 'gpkg_one "$0/{}"' "$base" | grep -c bad)
  echo "bad runs (-wal/-shm left or standalone copy unreadable): $bad/80 (8 parallel)"; [[ $bad -eq 0 ]]
}
check content-gpkg-standalone gpkg_standalone
check content-gpkg   python3 -I -c "$GPKG_PY" "$OUT/out.gpkg"
check content-3dtiles python3 -I -c "
import json,sys; d=json.load(open(sys.argv[1]+'/tileset.json')); assert 'root' in d and 'boundingVolume' in d['root']; print('tileset.json OK')" "$OUT/3dtiles"
check content-kml python3 -I -c "
import xml.dom.minidom as m,sys; d=m.parse(sys.argv[1]); print(len(d.getElementsByTagName('Placemark')),'placemarks')" "$OUT/out.kml"

# 異常系: 失敗したら「失敗した」と終了コードで伝えるべき
expect_fail() { # name args...
  local name=$1; shift
  "$BIN" "$@" > "$REPORT/$name.log" 2>&1; local rc=$?
  if [[ $rc -ne 0 ]]; then record "$name" PASS "exit=$rc"; else record "$name" FAIL "exit=0 on error (silent failure)"; fi
}
expect_fail e2e-err-missing-file  /nonexistent.gml --sink geojson --output "$OUT/x"
expect_fail e2e-err-non-gml       "$ROOT/README.md" --sink geojson --output "$OUT/x"
expect_fail e2e-err-bad-sink      "$IN" --sink nosuch --output "$OUT/x"
head -c 3000 "$IN" > "$OUT/truncated.gml"
expect_fail e2e-err-truncated-gml-exitcode "$OUT/truncated.gml" --sink geojson --output "$OUT/t"
expect_fail e2e-err-gltf-no-epsg-exitcode  "$IN" --sink gltf --output "$OUT/g"
: > "$OUT/empty.gml"   # 0バイト: 無限ループする既知不具合 (ROADMAP R-10)。timeout で打ち切る
timeout -s KILL 10 "$BIN" "$OUT/empty.gml" --sink geojson --output "$OUT/e" > "$REPORT/e2e-err-empty-file-hang.log" 2>&1
rc=$?
if [[ $rc -eq 137 ]]; then record e2e-err-empty-file-hang FAIL "hung (killed after 10s)"
elif [[ $rc -ne 0 ]]; then record e2e-err-empty-file-hang PASS "exit=$rc"
else record e2e-err-empty-file-hang FAIL "exit=0 on error"; fi

echo
echo "PASS=$PASS  FAIL=$FAIL  KNOWN_FAIL=$KNOWN   (report: verify-report/summary.txt)" | tee -a "$SUMMARY"
[[ $FAIL -eq 0 ]]
