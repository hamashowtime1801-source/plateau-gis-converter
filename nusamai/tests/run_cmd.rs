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

/// A fatal error during conversion must be reported with a non-zero exit code.
#[test]
fn test_run_cmd_fails_on_broken_gml() {
    let dir = tempfile::tempdir().unwrap();
    let src = std::fs::read(
        "../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml",
    )
    .unwrap();
    let broken = dir.path().join("broken.gml");
    std::fs::write(&broken, &src[..3000]).unwrap(); // truncated XML

    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg(&broken)
        .arg("--sink")
        .arg("geojson")
        .arg("--output")
        .arg(dir.path().join("out"))
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(
        stderr.contains("Fatal error"),
        "unexpected stderr: {stderr}"
    );
}

/// A sink error must be reported with a non-zero exit code
/// (the glTF sink requires a Japan Plane Rectangular CRS, so the default EPSG:4979 fails).
#[test]
fn test_run_cmd_fails_on_sink_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg("../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml")
        .arg("--sink")
        .arg("gltf")
        .arg("--output")
        .arg(dir.path().join("out"))
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(
        stderr.contains("Fatal error"),
        "unexpected stderr: {stderr}"
    );
}

/// The GeoPackage must be self-contained when the CLI exits.
/// If -wal/-shm files are left behind, users who copy only the .gpkg lose data.
/// The issue was timing-dependent, so run it several times with multiple input files
/// (a single small input rarely triggers the race).
#[test]
fn test_run_cmd_gpkg_is_self_contained() {
    for i in 0..10 {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.gpkg");
        let mut cmd = cargo_bin_cmd!("nusamai");
        cmd.arg("../nusamai-plateau/tests/data/kawasaki-shi/udx/urf/*.gml")
            .arg("--sink")
            .arg("gpkg")
            .arg("--output")
            .arg(&out)
            .assert()
            .success();

        for suffix in ["-wal", "-shm"] {
            let leftover = dir.path().join(format!("out.gpkg{suffix}"));
            assert!(
                !leftover.exists(),
                "run {i}: {} was left behind; data may not be in out.gpkg",
                leftover.display()
            );
        }
        let size = std::fs::metadata(&out).unwrap().len();
        assert!(size > 20_000, "run {i}: out.gpkg is only {size} bytes");
    }
}
