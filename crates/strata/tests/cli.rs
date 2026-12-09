//! The subcommands read the database URL only from `STRATA_DATABASE_URL`.

#[test]
fn no_variable_gives_an_error_that_names_it() {
    for args in [&["migrate"][..], &["api"], &["admin", "tenant", "list"]] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_strata"))
            .args(args)
            .env_remove("STRATA_DATABASE_URL")
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("STRATA_DATABASE_URL"),
            "{args:?}"
        );
    }
}

/// The storage settings of the spec document-upload: each error names its variable.
#[test]
fn api_stops_when_a_storage_setting_is_wrong() {
    let base = [
        (
            "STRATA_DATABASE_URL",
            "postgres://strata_api@localhost:6432/strata",
        ),
        ("AWS_ENDPOINT", "http://localhost:3900"),
        ("AWS_ACCESS_KEY_ID", "key"),
        ("AWS_SECRET_ACCESS_KEY", "secret"),
        ("AWS_DEFAULT_REGION", "garage"),
        ("AWS_BUCKET_NAME", "strata"),
        ("AWS_ALLOW_HTTP", "true"),
    ];
    // "No secret key", and "An http endpoint needs AWS_ALLOW_HTTP".
    for missing in ["AWS_SECRET_ACCESS_KEY", "AWS_ALLOW_HTTP"] {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_strata"));
        cmd.args(["api", "--listen", "127.0.0.1:0"]);
        for (k, v) in base {
            if k == missing {
                cmd.env_remove(k);
            } else {
                cmd.env(k, v);
            }
        }
        let out = cmd.output().unwrap();
        assert!(!out.status.success(), "{missing}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(missing),
            "{missing}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// Scenario "A setting that is missing" of the spec job-queue, and the role of the worker:
/// `strata worker` stops with an error that names the variable. Each case fails before the first
/// connection, so the test needs no service. The scenarios "A folder of a parser that is
/// missing", "An input folder that other users can read" and "No folder of a parser that is not
/// enabled" of 0161 are cases of the same rule.
#[test]
fn worker_stops_when_a_setting_is_wrong() {
    use std::os::unix::fs::PermissionsExt;
    let not_a_cgroup = std::env::temp_dir();
    let not_a_cgroup = not_a_cgroup.to_str().unwrap();
    // A folder of this user with mode 0700, for STRATA_INPUT_DIR.
    let private = std::env::temp_dir().join(format!("strata-cli-input-{}", std::process::id()));
    std::fs::create_dir_all(&private).unwrap();
    std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700)).unwrap();
    let private = private.to_str().unwrap().to_owned();
    let base = [
        (
            "STRATA_DATABASE_URL",
            "postgres://strata_worker@localhost:6432/strata",
        ),
        ("AWS_ENDPOINT", "http://localhost:3900"),
        ("AWS_ACCESS_KEY_ID", "key"),
        ("AWS_SECRET_ACCESS_KEY", "secret"),
        ("AWS_DEFAULT_REGION", "garage"),
        ("AWS_BUCKET_NAME", "strata"),
        ("AWS_ALLOW_HTTP", "true"),
        ("STRATA_NSJAIL", "/bin/sh"),
        ("STRATA_EXTRACT", "/bin/sh"),
        ("STRATA_CGROUP", not_a_cgroup),
        ("STRATA_PDF_PARSERS", "accurate,fast,robust"),
        ("STRATA_INPUT_DIR", &private),
        ("STRATA_MUTOOL", "/bin"),
        ("STRATA_PDFIUM", "/bin"),
        ("STRATA_JRE", "/bin"),
        ("STRATA_PDFBOX", "/bin"),
    ];
    // (the variable that the error names, the changes of `base`: `None` removes a variable)
    type Changes<'a> = Vec<(&'a str, Option<&'a str>)>;
    let cases: Vec<(&str, Changes)> = vec![
        ("STRATA_NSJAIL", vec![("STRATA_NSJAIL", None)]),
        ("STRATA_EXTRACT", vec![("STRATA_EXTRACT", None)]),
        ("STRATA_CGROUP", vec![("STRATA_CGROUP", None)]),
        (
            "STRATA_EXTRACT",
            vec![("STRATA_EXTRACT", Some("/no/such/strata-extract"))],
        ),
        ("STRATA_CGROUP", vec![]),
        // The spec job-queue: `strata worker` connects as `strata_worker` only.
        (
            "STRATA_DATABASE_URL",
            vec![(
                "STRATA_DATABASE_URL",
                Some("postgres://strata_api@localhost:6432/strata"),
            )],
        ),
        ("STRATA_INPUT_DIR", vec![("STRATA_INPUT_DIR", None)]),
        ("STRATA_MUTOOL", vec![("STRATA_MUTOOL", None)]),
        ("STRATA_PDFIUM", vec![("STRATA_PDFIUM", None)]),
        ("STRATA_JRE", vec![("STRATA_JRE", None)]),
        ("STRATA_PDFBOX", vec![("STRATA_PDFBOX", None)]),
        (
            "STRATA_PDFBOX",
            vec![("STRATA_PDFBOX", Some("/no/such/folder"))],
        ),
        // The temporary folder gives rights to other users.
        (
            "STRATA_INPUT_DIR",
            vec![("STRATA_INPUT_DIR", Some(not_a_cgroup))],
        ),
        // Only accurate: no other folder is read, so the next error is the cgroup.
        (
            "STRATA_CGROUP",
            vec![
                ("STRATA_PDF_PARSERS", Some("accurate")),
                ("STRATA_PDFIUM", None),
                ("STRATA_JRE", None),
                ("STRATA_PDFBOX", None),
            ],
        ),
    ];
    for (name, changes) in cases {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_strata"));
        cmd.arg("worker").env_clear();
        for (k, v) in base {
            cmd.env(k, v);
        }
        for (k, v) in &changes {
            match v {
                Some(v) => cmd.env(k, v),
                None => cmd.env_remove(k),
            };
        }
        // The coverage build writes its profile where the variable says.
        if let Ok(p) = std::env::var("LLVM_PROFILE_FILE") {
            cmd.env("LLVM_PROFILE_FILE", p);
        }
        let out = cmd.output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{changes:?}");
        assert!(stderr.contains(name), "{name} {changes:?}: {stderr}");
    }
    std::fs::remove_dir(&private).unwrap();
}

/// Task 1.2 of search-and-status: `STRATA_STATUS_RETRY_AFTER` out of its range stops `strata api`
/// with an error that names the variable.
#[test]
fn api_stops_when_the_status_retry_after_is_wrong() {
    for value in ["0", "3601", "x"] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_strata"))
            .args(["api", "--listen", "127.0.0.1:0"])
            .env(
                "STRATA_DATABASE_URL",
                "postgres://strata_api@localhost:6432/strata",
            )
            .env("AWS_ENDPOINT", "http://localhost:3900")
            .env("AWS_ACCESS_KEY_ID", "key")
            .env("AWS_SECRET_ACCESS_KEY", "secret")
            .env("AWS_DEFAULT_REGION", "garage")
            .env("AWS_BUCKET_NAME", "strata")
            .env("AWS_ALLOW_HTTP", "true")
            .env("STRATA_STATUS_RETRY_AFTER", value)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{value}");
        assert!(
            stderr.contains("STRATA_STATUS_RETRY_AFTER"),
            "{value}: {stderr}"
        );
    }
}
