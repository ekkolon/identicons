//! End-to-end tests of the compiled binary.

#![cfg(feature = "cli")]

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use identicon::Identicon;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_identicon"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("identicon-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn writes_default_named_file_in_cwd() {
    let dir = scratch("cwd");
    std::fs::create_dir_all(&dir).unwrap();
    let st = bin().arg("583231").current_dir(&dir).status().unwrap();
    assert!(st.success());
    let got = std::fs::read(dir.join("583231.png")).unwrap();
    assert_eq!(got, Identicon::from_user_id(583_231).to_png().unwrap());
}

#[test]
fn output_flag_forms_agree() {
    let a = scratch("a.png");
    let b = scratch("b.png");
    assert!(bin().args(["1", "-o"]).arg(&a).status().unwrap().success());
    assert!(
        bin()
            .arg("1")
            .arg(format!("--output={}", b.display()))
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(std::fs::read(a).unwrap(), std::fs::read(b).unwrap());
}

#[test]
fn stdout_streams_the_library_png() {
    let mut child = bin()
        .args(["2", "-o", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(bytes, Identicon::from_user_id(2).to_png().unwrap());
}

#[test]
fn info_prints_digest_colour_grid_and_writes_nothing() {
    let dir = scratch("info");
    std::fs::create_dir_all(&dir).unwrap();
    let out = bin()
        .args(["583231", "--info"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    let icon = Identicon::from_user_id(583_231);
    let [r, g, b] = icon.color();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "sha3-512 {}\ncolor  #{r:02x}{g:02x}{b:02x}\ngrid\n{}",
            icon.identity(),
            icon.grid_ascii()
        )
    );
    assert!(!dir.join("583231.png").exists());
}

#[test]
fn seed_mode_matches_library() {
    let out = scratch("seed.png");
    assert!(
        bin()
            .args(["--seed", "héllo", "-o"])
            .arg(&out)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        std::fs::read(out).unwrap(),
        Identicon::from_seed("héllo".as_bytes()).to_png().unwrap()
    );
}

#[test]
fn usage_errors_exit_2_and_print_to_stderr_only() {
    for args in [
        &["octocat"][..],
        &[],
        &["1", "--seed", "x"],
        &["--bogus"],
        &["1", "--info", "-o", "-"],
    ] {
        let out = bin().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?} must not write to stdout");
        assert!(
            String::from_utf8_lossy(&out.stderr).starts_with("identicon: "),
            "{args:?}"
        );
    }
}

#[test]
fn io_errors_exit_1() {
    let out = bin()
        .args(["1", "-o", "/nonexistent-dir-identicon/x.png"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, [] as [u8; 0]);
}

#[test]
fn help_and_version() {
    let h = bin().arg("--help").output().unwrap();
    assert!(h.status.success() && String::from_utf8_lossy(&h.stdout).contains("USAGE"));
    let v = bin().arg("-V").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&v.stdout),
        concat!("identicon ", env!("CARGO_PKG_VERSION"), "\n")
    );
}

#[test]
fn rejects_duplicate_flags_and_unexpected_inline_values() {
    for args in [
        &["--info=true", "1"][..],
        &["--help=true"],
        &["--seed=x", "--seed=y"],
        &["1", "-o", "a", "--output=b"],
        &["18446744073709551616"],
    ] {
        assert_eq!(
            bin().args(args).output().unwrap().status.code(),
            Some(2),
            "{args:?}"
        );
    }
    assert!(
        bin()
            .args(["18446744073709551615", "--info"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[cfg(unix)]
#[test]
fn handles_non_utf8_paths_and_rejects_non_utf8_seeds() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let filename = OsString::from_vec(b"invalid-\xff.png".to_vec());
    let file = scratch("binary-path").with_file_name(&filename);
    // POSIX arguments can carry arbitrary bytes, but some filesystems
    // (including APFS) reject non-UTF-8 names before any bytes are written.
    let path_supported = std::fs::File::create(&file).is_ok();
    if path_supported {
        std::fs::remove_file(&file).unwrap();
    }
    let output = bin().args(["1", "-o"]).arg(&file).output().unwrap();
    assert_eq!(output.status.code(), Some(i32::from(!path_supported)));
    if path_supported {
        std::fs::remove_file(&file).unwrap();
    }
    let out = bin().arg("--seed").arg(filename).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, [] as [u8; 0]);
}
