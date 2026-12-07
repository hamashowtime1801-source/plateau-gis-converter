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
