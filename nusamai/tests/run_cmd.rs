use assert_cmd::cargo::cargo_bin_cmd;

#[test]
fn test_run_cmd() {
    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg("../nusamai-plateau/tests/data/sendai-shi/udx/urf/574026_urf_6668_huchi_op.gml")
        .arg("--sink")
        .arg("noop")
        .arg("--output")
        .arg("dummy")
        .arg("--rules")
        .arg("./tests/rules.json")
        .arg("--schema")
        .arg("schema.json")
        .assert();
    assert.success();
}

/// 変換中に致命的エラーが起きたら、終了コードで失敗を伝えること (ROADMAP R-02)
#[test]
fn test_run_cmd_fails_on_broken_gml() {
    let dir = tempfile::tempdir().unwrap();
    let src = std::fs::read(
        "../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml",
    )
    .unwrap();
    let broken = dir.path().join("broken.gml");
    std::fs::write(&broken, &src[..3000]).unwrap(); // 途中で切れた XML

    let mut cmd = cargo_bin_cmd!("nusamai");
    cmd.arg(&broken)
        .arg("--sink")
        .arg("geojson")
        .arg("--output")
        .arg(dir.path().join("out"))
        .assert()
        .failure();
}

/// sink の初期化エラー (glTF は平面直角座標系が必須) でも失敗を伝えること (ROADMAP R-02)
#[test]
fn test_run_cmd_fails_on_sink_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = cargo_bin_cmd!("nusamai");
    cmd.arg("../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml")
        .arg("--sink")
        .arg("gltf")
        .arg("--output")
        .arg(dir.path().join("out"))
        .assert()
        .failure();
}
