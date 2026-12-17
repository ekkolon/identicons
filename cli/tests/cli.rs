//! End-to-end tests of the compiled binary.

use std::io::Read;
use std::process::{Command, Stdio};

use identicons::Identicon;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_identicon"))
}

#[test]
fn writes_default_named_file_in_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let st = bin()
        .arg("583231")
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(st.success());
    let got = std::fs::read(dir.path().join("583231.png")).unwrap();
    assert_eq!(got, Identicon::from_user_id(583_231).to_png().unwrap());
}

#[test]
fn output_flag_forms_agree() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.png");
    let b = dir.path().join("b.png");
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
    let dir = tempfile::tempdir().unwrap();
    let out = bin()
        .args(["583231", "--info"])
        .current_dir(dir.path())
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
    assert!(!dir.path().join("583231.png").exists());
}

#[test]
fn seed_mode_matches_library() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("seed.png");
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
            String::from_utf8_lossy(&out.stderr).starts_with("error: "),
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
    assert!(h.status.success() && String::from_utf8_lossy(&h.stdout).contains("Usage:"));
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
    let dir = tempfile::tempdir().unwrap();
    let filename = OsString::from_vec(b"invalid-\xff.png".to_vec());
    let file = dir.path().join(&filename);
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

#[test]
fn named_configuration_matches_the_library() {
    use identicons::{Layout, Palette, Renderer, Symmetry, VisualConfig, VisualProfile};

    let output = bin()
        .args([
            "--seed",
            "alice",
            "--namespace",
            "org.example",
            "--format",
            "svg",
            "--profile",
            "dense",
            "--symmetry",
            "vertical",
            "--size",
            "63",
            "--foreground",
            "#fafafa,ffff00",
            "--background",
            "#181818",
            "-o",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let palette = Palette::new(&[[250; 3], [255, 255, 0]], [24; 3]).unwrap();
    let config = VisualConfig::new(VisualProfile::DenseV1, Symmetry::Vertical, palette);
    let icon = config.derive(b"org.example", b"alice");
    let renderer = Renderer::new(&icon, Layout::for_profile(63, config.profile).unwrap()).unwrap();
    let mut svg = String::new();
    renderer.write_svg(&mut svg).unwrap();
    assert_eq!(output.stdout, svg.as_bytes());
}

#[test]
fn indexed_png_can_be_written_to_stdout() {
    let output = bin()
        .args([
            "1",
            "--theme=dark",
            "--size=17",
            "--format=png-indexed",
            "-o",
            "-",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let reader = png::Decoder::new(std::io::Cursor::new(output.stdout))
        .read_info()
        .unwrap();
    assert_eq!((reader.info().width, reader.info().height), (17, 17));
    assert_eq!(reader.info().color_type, png::ColorType::Indexed);
    assert_eq!(reader.info().bit_depth, png::BitDepth::One);
}

#[test]
fn invalid_options_leave_existing_output_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("unchanged.png");
    std::fs::write(&path, b"prior file").unwrap();
    for options in [
        &["--profile", "dense", "--size", "16"][..],
        &["--size", "64", "--margin", "28"],
        &["--foreground", "#bad"],
        &["--foreground", "#181818", "--background", "#181818"],
        &["--format", "jpeg"],
        &["--size", "64", "--size", "72"],
    ] {
        let output = bin()
            .arg("1")
            .args(options)
            .arg("-o")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{options:?}");
        assert_eq!(std::fs::read(&path).unwrap(), b"prior file");
    }
}

#[test]
fn seed_file_hashes_exact_binary_contents_with_namespace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("binary-seed");
    let seed: Vec<_> = (0..=u8::MAX).cycle().take(20_001).collect();
    std::fs::write(&path, &seed).unwrap();
    let output = bin()
        .arg("--seed-file")
        .arg(&path)
        .args(["--namespace", "org.example", "--info"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let identity = identicons::IdentityDigest::in_namespace(b"org.example", &seed);
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .starts_with(&format!("sha3-512 {identity}\n"))
    );
}

#[test]
fn compact_png_is_available_from_cli() {
    let output = bin()
        .args([
            "1",
            "--format",
            "png-indexed",
            "--compression",
            "compact",
            "-o",
            "-",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let reader = png::Decoder::new(std::io::Cursor::new(output.stdout))
        .read_info()
        .unwrap();
    assert_eq!(reader.info().bit_depth, png::BitDepth::One);
    assert_eq!(reader.info().color_type, png::ColorType::Indexed);
    let output = bin()
        .args(["1", "--format", "svg", "--compression", "compact"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn direct_output_is_explicit_for_symlinks() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();

    let target = dir.path().join("symlink-target.png");
    let alias = dir.path().join("symlink-alias.png");
    std::fs::write(&target, b"old image").unwrap();
    symlink(&target, &alias).unwrap();

    let publish = bin().args(["1", "-o"]).arg(&alias).output().unwrap();
    assert_eq!(publish.status.code(), Some(1));
    assert_eq!(std::fs::read(&target).unwrap(), b"old image");
    let publish = bin()
        .args(["1", "--in-place", "-o"])
        .arg(&alias)
        .output()
        .unwrap();
    assert!(publish.status.success());
    assert_eq!(
        std::fs::read(&target).unwrap(),
        Identicon::from_user_id(1).to_png().unwrap()
    );
}

#[test]
fn text_seed_uses_singular_default_filename() {
    let dir = tempfile::tempdir().unwrap();
    let status = bin()
        .args(["--seed", "alice"])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        std::fs::read(dir.path().join("identicon.png")).unwrap(),
        Identicon::from_seed(b"alice").to_png().unwrap()
    );
}

#[test]
fn source_conflicts_and_stdout_conflicts_are_usage_errors() {
    for args in [
        &["--seed", "alice", "--seed-file", "seed.dat"][..],
        &["1", "--seed-file", "seed.dat"],
        &["1", "--in-place", "-o", "-"],
        &["1", "--info", "--in-place"],
        &["1", "--force", "-o", "-"],
        &["1", "--info", "--force"],
        &["1", "--force", "--in-place"],
        &["1", "--info", "--info"],
    ] {
        let output = bin().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn namespaced_numeric_ids_match_canonical_text() {
    for id in [0, 10, u64::MAX] {
        let decimal = id.to_string();
        let info = |args: &[&str]| {
            let output = bin()
                .args(args)
                .args(["--namespace", "org.users", "--info"])
                .output()
                .unwrap();
            assert!(output.status.success());
            output.stdout
        };
        let numeric = info(&[&decimal]);
        assert_eq!(numeric, info(&["--seed", &decimal]));
        let digest = identicons::IdentityDigest::from_user_id(b"org.users", id);
        assert!(numeric.starts_with(format!("sha3-512 {digest}\n").as_bytes()));
    }
}

#[test]
fn invalid_grid_is_reported_before_reading_input() {
    let dir = tempfile::tempdir().unwrap();
    let result = bin()
        .current_dir(dir.path())
        .args([
            "--seed-file",
            "missing",
            "--profile",
            "dense",
            "--size",
            "32",
            "--margin",
            "4",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(result.stdout, [] as [u8; 0]);
    assert!(String::from_utf8_lossy(&result.stderr).contains("27 px"));
}

#[test]
fn seed_files_are_never_image_destinations() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("identicon.png");
    let alias = dir.path().join("alias.png");
    std::fs::write(&input, b"source data").unwrap();
    std::fs::hard_link(&input, &alias).unwrap();
    for options in [
        &[][..],
        &["-o", "./identicon.png"],
        &["--in-place", "-o", "alias.png"],
        &["--force", "-o", "alias.png"],
        &["--info", "-o", "alias.png"],
    ] {
        let result = bin()
            .current_dir(dir.path())
            .args(["--seed-file", "identicon.png"])
            .args(options)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{options:?}");
        assert_eq!(result.stdout, [] as [u8; 0]);
        assert!(String::from_utf8_lossy(&result.stderr).contains("seed file"));
        assert_eq!(std::fs::read(&input).unwrap(), b"source data");
        assert_eq!(std::fs::read(&alias).unwrap(), b"source data");
    }
}

#[test]
fn existing_outputs_require_explicit_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("identicon.png");
    std::fs::write(&path, b"existing data").unwrap();

    for options in [&[][..], &["-o", "identicon.png"]] {
        let result = bin()
            .args(["--seed", "alice"])
            .args(options)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&result.stderr).contains("--force"));
        assert_eq!(std::fs::read(&path).unwrap(), b"existing data");
    }

    let result = bin()
        .args(["--seed", "alice", "--force"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        std::fs::read(&path).unwrap(),
        Identicon::from_seed(b"alice").to_png().unwrap()
    );
}

#[test]
fn stdin_requires_exact_byte_length_and_preserves_binary_seeds() {
    use std::io::Write;

    let seed = b"alice\0\xff";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("avatar.png");
    for length in [0, seed.len() - 1, seed.len(), seed.len() + 1] {
        let mut child = bin()
            .args([
                "--stdin-bytes",
                &length.to_string(),
                "--namespace",
                "app.users",
            ])
            .arg("-o")
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(seed).unwrap();
        let result = child.wait_with_output().unwrap();
        if length == seed.len() {
            assert!(result.status.success());
            let expected = Identicon::in_namespace(b"app.users", seed)
                .to_png()
                .unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), expected);
            std::fs::remove_file(&path).unwrap();
        } else {
            assert_eq!(result.status.code(), Some(1));
            assert!(!path.exists());
        }
    }

    let result = bin()
        .args(["--stdin-bytes", "0", "--info"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .starts_with(&format!(
                "sha3-512 {}\n",
                identicons::IdentityDigest::from_seed(b"")
            ))
    );

    for args in [
        &["--stdin-bytes", "2", "42"][..],
        &["--stdin-bytes", "2", "--seed", "ab"],
        &["--stdin-bytes", "2", "--seed-file", "seed"],
        &["--stdin-bytes", "-1"],
    ] {
        assert_eq!(bin().args(args).output().unwrap().status.code(), Some(2));
    }
}

#[test]
fn json_metadata_has_a_versioned_schema_and_no_implicit_output() {
    use identicons::IdentityDigest;

    let dir = tempfile::tempdir().unwrap();
    let result = bin()
        .args(["--seed", "alice", "--size", "32", "--info-json"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stderr, [] as [u8; 0]);
    assert!(!dir.path().join("identicon.png").exists());

    let icon = Identicon::from_seed(b"alice");
    let [r, g, b] = icon.color();
    let [br, bg, bb] = icon.background();
    let rows = icon.grid_ascii();
    let rows = rows.lines().collect::<Vec<_>>().join("\",\"");
    let expected = format!(
        "{{\"schema_version\":1,\"identity_format\":\"{}\",\"digest\":\"{}\",\
         \"foreground\":\"#{r:02x}{g:02x}{b:02x}\",\
         \"background\":\"#{br:02x}{bg:02x}{bb:02x}\",\"edge\":32,\"grid\":[\"{rows}\"]}}\n",
        IdentityDigest::FORMAT,
        icon.identity()
    );
    assert_eq!(result.stdout, expected.as_bytes());

    let path = dir.path().join("explicit.png");
    let result = bin()
        .args(["--seed", "alice", "--size", "32", "--info-json", "-o"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, expected.as_bytes());
    assert!(path.exists());

    for args in [
        &["1", "--info", "--info-json"][..],
        &["1", "--info-json", "-o", "-"],
        &["1", "--info-json", "--force"],
        &["1", "--info-json", "--in-place"],
    ] {
        let result = bin().args(args).output().unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(result.stdout, [] as [u8; 0]);
    }
}

#[test]
fn metadata_is_not_emitted_when_image_publication_fails() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.png");
    std::fs::write(&path, b"preserve").unwrap();
    for metadata in ["--info", "--info-json"] {
        let result = bin()
            .args(["--seed", "alice", metadata, "-o"])
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(result.stdout, [] as [u8; 0]);
        assert_eq!(std::fs::read(&path).unwrap(), b"preserve");
    }
}

#[test]
fn thumbnail_matches_explicit_geometry_and_rejects_conflicting_margins() {
    let render = |args: &[&str]| {
        bin()
            .args(["42", "--size", "32", "-o", "-"])
            .args(args)
            .output()
            .unwrap()
    };
    let thumbnail = render(&["--thumbnail"]);
    let explicit = render(&["--margin", "1"]);
    assert!(thumbnail.status.success() && explicit.status.success());
    assert_eq!(thumbnail.stdout, explicit.stdout);
    assert_ne!(thumbnail.stdout, render(&[]).stdout);
    let conflict = render(&["--thumbnail", "--margin", "1"]);
    assert_eq!(conflict.status.code(), Some(2));
    assert_eq!(conflict.stdout, [] as [u8; 0]);
}

#[test]
fn minimum_pattern_bits_checks_the_selected_symmetry_before_reading_input() {
    let rejected = bin()
        .args(["--stdin-bytes", "1", "--profile", "classic"])
        .args(["--min-pattern-bits", "120", "--info-json"])
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(2));
    assert_eq!(rejected.stdout, [] as [u8; 0]);
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("provides 15"));

    for (axis, minimum, accepted) in [
        ("horizontal", "125", true),
        ("vertical", "126", false),
        ("none", "225", true),
        ("none", "226", false),
    ] {
        let out = bin()
            .args(["42", "--profile", "blocks", "--symmetry", axis])
            .args(["--min-pattern-bits", minimum, "--info-json"])
            .output()
            .unwrap();
        assert_eq!(out.status.success(), accepted);
        assert_eq!(out.stdout.is_empty(), !accepted);
    }
}
