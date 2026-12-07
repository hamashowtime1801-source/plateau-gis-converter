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

/// An input file without any XML element (e.g. an empty file) must fail instead of hanging.
#[test]
fn test_run_cmd_fails_on_empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let empty = dir.path().join("empty.gml");
    std::fs::write(&empty, b"").unwrap();

    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg(&empty)
        .arg("--sink")
        .arg("geojson")
        .arg("--output")
        .arg(dir.path().join("out"))
        .timeout(std::time::Duration::from_secs(30))
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(
        stderr.contains("Fatal error"),
        "unexpected stderr: {stderr}"
    );
}

/// The rename rules in tests/rules.json must actually be applied to the output.
/// (Keys need a namespace prefix such as `gml:name` or `*:name`; bare keys match nothing.)
#[test]
fn test_run_cmd_rules_rename_is_applied() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg("../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml")
        .arg("--sink")
        .arg("geojson")
        .arg("--output")
        .arg(&out)
        .arg("--rules")
        .arg("./tests/rules.json")
        .assert()
        .success();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    assert!(
        !stderr.contains("does not match"),
        "unexpected warning: {stderr}"
    );

    let geojson: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("Building.geojson")).unwrap()).unwrap();
    // Check all features: the output order is not deterministic (parallel processing),
    // and not every building has every attribute.
    let features = geojson["features"].as_array().unwrap();
    let has_key = |key: &str| {
        features
            .iter()
            .any(|f| f["properties"].as_object().unwrap().contains_key(key))
    };
    for renamed in ["名前", "高さ"] {
        assert!(has_key(renamed), "{renamed} not found in any feature");
    }
    for original in ["name", "measuredHeight"] {
        assert!(!has_key(original), "{original} was not renamed");
    }
}

/// Rename rules that cannot match any attribute should be reported as warnings,
/// so that users notice mistakes such as a missing namespace prefix or a typo.
#[test]
fn test_run_cmd_warns_unmatched_rename_rules() {
    let dir = tempfile::tempdir().unwrap();
    let rules = dir.path().join("rules.json");
    std::fs::write(
        &rules,
        r#"{"rename": {
            "name": "名前",
            "bldg:measuredHieght": "高さ",
            "*:noSuchAttribute": "x",
            "bldg:measuredHeight": "高さ",
            "延床面積": "floor_area"
        }}"#,
    )
    .unwrap();

    let mut cmd = cargo_bin_cmd!("nusamai");
    let assert = cmd
        .arg("../nusamai-plateau/tests/data/yokosuka-shi/udx/bldg/52397519_bldg_6697_op.gml")
        .arg("--sink")
        .arg("noop")
        .arg("--output")
        .arg(dir.path().join("out"))
        .arg("--rules")
        .arg(&rules)
        .assert()
        .success(); // warnings only; the conversion still succeeds
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();

    // missing namespace prefix, with a suggestion
    assert!(stderr.contains(r#""name" does not match"#), "{stderr}");
    assert!(stderr.contains(r#""*:name""#), "{stderr}");
    // typo and unknown wildcard
    assert!(
        stderr.contains(r#""bldg:measuredHieght" does not match"#),
        "{stderr}"
    );
    assert!(
        stderr.contains(r#""*:noSuchAttribute" does not match"#),
        "{stderr}"
    );
    // a valid rule, and a bare key that may target a generic attribute, are not reported
    assert!(
        !stderr.contains(r#""bldg:measuredHeight" does not match"#),
        "{stderr}"
    );
    assert!(!stderr.contains(r#""延床面積" does not match"#), "{stderr}");
}
