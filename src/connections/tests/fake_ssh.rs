// Profile SSH against a stand-in `ssh`: the exact command lines gitcraft builds, and that only an
// accepted identity reaches the transport. Included to keep libtest names under
// `connections::tests`. What real OpenSSH makes of them is checked by the ignored real-OpenSSH
// tests, which ci/test-ssh-transport.py runs.

/// A stand-in `ssh` in `dir` that records each command line (NUL-separated) as `call-<n>`. For
/// `-G` with `ControlPath=none` it prints the file `config`; for the fenced expansion probe, a
/// `controlpath` line holding the bytes of the file `expanded` and the fence, as OpenSSH prints
/// an expanded ControlPath; anything else is the transport, which exits 7.
#[cfg(unix)]
fn fake_ssh(dir: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("ssh");
    std::fs::write(
        &script,
        r#"#!/bin/sh
dir=$(dirname "$0")
n=$(ls "$dir" | grep -c '^call-')
printf '%s\0' "$@" > "$dir/call-$n"
for arg; do
  if [ "$arg" = -G ]; then
    if [ "$2" = ControlPath=none ]; then exec cat "$dir/config"; fi
    printf 'controlpath '
    cat "$dir/expanded"
    printf '__GITCRAFT_IDENTITY_END__\ncontrolmaster false\n'
    exit 0
  fi
done
exit 7
"#,
    )
    .map_err(|e| e.to_string())?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    Ok(script)
}

/// How the expansion probe expands an identity: the value, and the probe's quoted ControlPath.
#[cfg(unix)]
type Expansion<'a> = Option<(String, &'a str)>;

#[cfg(unix)]
fn fake_ssh_calls(dir: &Path) -> Result<Vec<Vec<String>>, String> {
    let mut calls = Vec::new();
    while let Ok(bytes) = std::fs::read(dir.join(format!("call-{}", calls.len()))) {
        let args = bytes
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect();
        calls.push(args);
    }
    Ok(calls)
}

#[cfg(unix)]
#[test]
fn profile_ssh_pins_its_key_in_every_ssh_command_line_and_stops_before_other_identities()
-> Result<(), String> {
    let dir = std::env::temp_dir().join(format!(
        "gitcraft-profile-ssh-fake-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ssh = fake_ssh(&dir)?;
    let key = dir.join("fixture.invalid 'quoted' \\ key");
    std::fs::write(&key, "").map_err(|e| e.to_string())?;
    let absolute = key.to_string_lossy().into_owned();
    let other = dir.join("other-key").to_string_lossy().into_owned();
    let args = vec![
        "-F".to_owned(),
        dir.join("ssh_config").to_string_lossy().into_owned(),
        "fixture".into(),
    ];
    let pinned = |control_path: &str, tail: &[&str]| -> Vec<String> {
        let mut line: Vec<String> = [
            "-o",
            &format!("ControlPath={control_path}"),
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPersist=no",
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "IdentityAgent=none",
            "-o",
            "CertificateFile=none",
            "-o",
            "PKCS11Provider=none",
            "-o",
            "ForwardAgent=no",
            "-o",
            "PreferredAuthentications=publickey",
            "-i",
            &absolute,
        ]
        .into_iter()
        .chain(tail.iter().copied())
        .map(str::to_owned)
        .collect();
        line.extend(args.iter().cloned());
        line
    };
    let variable = "${FIXTURE_IDENTITY}";
    let fenced = r#""${FIXTURE_IDENTITY}__GITCRAFT_IDENTITY_END__""#;
    let tilde = r#"~/x/%d "quoted" \ key"#;
    // (identity `ssh -G` prints, expanded value and the probe's ControlPath, accepted)
    let cases: Vec<(&str, Expansion<'_>, bool)> = vec![
        (absolute.as_str(), None, true),
        (variable, Some((absolute.clone(), fenced)), true),
        (variable, Some((format!("{absolute}\nother-key"), fenced)), false),
        (variable, Some((format!("{absolute}\r"), fenced)), false),
        (variable, Some((format!("{absolute} "), fenced)), false),
        (variable, Some((other.clone(), fenced)), false),
        (
            tilde,
            Some((
                absolute.clone(),
                r#""~/x/%d \"quoted\" \\ key__GITCRAFT_IDENTITY_END__""#,
            )),
            true,
        ),
        (other.as_str(), None, false),
    ];
    for (identity, expansion, accepted) in cases {
        for n in 0..3 {
            let _ = std::fs::remove_file(dir.join(format!("call-{n}")));
        }
        std::fs::write(
            dir.join("config"),
            format!("host fixture\nidentityfile {identity}\ncertificatefile none\n"),
        )
        .map_err(|e| e.to_string())?;
        if let Some((expanded, _)) = &expansion {
            std::fs::write(dir.join("expanded"), expanded).map_err(|e| e.to_string())?;
        }
        let result = with_fake_ssh(&ssh, || run_ssh(&absolute, &args));
        let calls = fake_ssh_calls(&dir)?;
        let case = format!("{identity:?} {expansion:?}");
        let mut expected = vec![pinned("none", &["-G"])];
        if let Some((_, control_path)) = expansion {
            expected.push(pinned(control_path, &["-G"]));
        }
        if accepted {
            expected.push(pinned("none", &[]));
            assert_eq!(result, Ok(7), "{case}");
        } else {
            assert!(result.is_err(), "{case}: {result:?}");
        }
        assert_eq!(calls, expected, "{case}");
    }
    // Plink's options and a relative key are refused before any ssh starts.
    for (key, args) in [
        (absolute.as_str(), vec!["-P".to_owned(), "2222".into(), "fixture".into()]),
        ("relative key", args.clone()),
    ] {
        let _ = std::fs::remove_file(dir.join("call-0"));
        assert!(with_fake_ssh(&ssh, || run_ssh(key, &args)).is_err());
        assert!(fake_ssh_calls(&dir)?.is_empty(), "{key} {args:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}
