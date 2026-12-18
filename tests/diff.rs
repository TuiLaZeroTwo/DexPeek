use std::process::Command;
#[path = "../src/fixture.rs"]
mod fixture;

#[test]
fn cli_diff() {
    let apk = fixture::apk();
    let dex = apk.with_extension("dex");
    std::fs::write(&dex, fixture::tiny()).unwrap();
    let run = |kind: &str| {
        Command::new(env!("CARGO_BIN_EXE_dexpeek"))
            .arg("diff")
            .arg(&dex)
            .arg(&apk)
            .arg(kind)
            .output()
            .unwrap()
    };
    let classes = run("classes");
    assert!(classes.status.success() && classes.stdout.is_empty());
    let strings = run("strings");
    assert_eq!(
        strings.stdout,
        b"+ I\n+ J\n+ Ldemo/Log;\n+ V\n+ VI\n+ VJ\n+ run\n+ write\n"
    );
    assert_eq!(run("methods").status.code(), Some(2));
    std::fs::write(&apk, b"broken").unwrap();
    let fail = run("strings");
    assert_eq!(fail.status.code(), Some(1));
    assert!(fail.stdout.is_empty());
    std::fs::remove_file(apk).unwrap();
    std::fs::remove_file(dex).unwrap();
}
