//! L1 tests of the spec pdf-parser (tech design 0161): `STRATA_PDF_PARSERS` and the field
//! `pdf_parser` of the start of an upload.

mod common;

use std::process::Command;

use common::*;
use strata::parsers::PARSERS_VAR;

/// Scenario "A list that is not valid": `strata api` and `strata worker` stop with an error that
/// names the variable, before they read a setting of the storage or of the sandbox.
#[test]
fn a_list_that_is_not_valid_stops_the_process() {
    for (args, role) in [
        (&["api", "--listen", "127.0.0.1:0"][..], "strata_api"),
        (&["worker"][..], "strata_worker"),
    ] {
        for bad in ["accurate,mupdf", ""] {
            let mut cmd = Command::new(strata_bin());
            cmd.args(args)
                .env_clear()
                .env(
                    strata::DATABASE_URL,
                    format!("postgres://{role}:{role}@localhost:{PGBOUNCER}/strata"),
                )
                .env(PARSERS_VAR, bad);
            // The coverage build writes its profile where the variable says.
            if let Ok(p) = std::env::var("LLVM_PROFILE_FILE") {
                cmd.env("LLVM_PROFILE_FILE", p);
            }
            let out = cmd.output().unwrap();
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{args:?} {bad:?}: {stderr}");
            assert!(stderr.contains(PARSERS_VAR), "{args:?} {bad:?}: {stderr}");
        }
    }
}
