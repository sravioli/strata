//! L1 tests of the spec pdf-parser (tech design 0161): `STRATA_PDF_PARSERS` and the field
//! `pdf_parser` of the start of an upload.

mod common;

use std::process::Command;

use axum::http::StatusCode;
use common::api::*;
use common::*;
use serde_json::{Value, json};
use strata::api::{AppState, router};
use strata::parsers::{PARSERS_VAR, PdfParser};
use strata::upload::Bounds;
use uuid::Uuid;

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

/// The body of a start with `pdf_parser` set to `value`.
fn with_parser(value: Value) -> Value {
    let mut b = body(10);
    b["pdf_parser"] = value;
    b
}

async fn parser_of(w: &World, d: Uuid, r: i32) -> String {
    w.su.query_one(
        "select pdf_parser from revisions where document_id = $1 and revision = $2",
        &[&d, &r],
    )
    .await
    .unwrap()
    .get(0)
}

/// TC-161-02, and the scenario "Values that are not one of the three": `400`, and no document
/// and no revision. A revision row and its row of `upload_slots` come from one statement.
#[tokio::test]
async fn tc_161_02_a_value_that_is_not_one_of_the_three() {
    let w = world().await;
    let (d, _, _) = w.started(&w.a, None, 10).await;
    for bad in [
        json!("mupdf"),
        json!(""),
        json!("Accurate"),
        json!(1),
        Value::Null,
    ] {
        for document in [None, Some(d)] {
            let a = w.start(&w.a, document, with_parser(bad.clone())).await;
            assert_eq!(a.status, StatusCode::BAD_REQUEST, "{bad} {document:?}");
        }
    }
    assert_eq!(w.rows(&w.a).await, (1, 1));
}

/// TC-161-08: with `STRATA_PDF_PARSERS` set to `accurate`, `robust` and `fast` get `400`.
#[tokio::test]
async fn tc_161_08_a_value_that_the_deployment_does_not_enable() {
    let mut w = world().await;
    w.app = router(AppState {
        pdf_parsers: vec![PdfParser::Accurate],
        ..test_state(api_pool(), Bounds::default())
    });
    for value in ["robust", "fast"] {
        let a = w.start(&w.a, None, with_parser(json!(value))).await;
        assert_eq!(a.status, StatusCode::BAD_REQUEST, "{value}");
    }
    assert_eq!(w.rows(&w.a).await, (0, 0));
    let a = w.start(&w.a, None, with_parser(json!("accurate"))).await;
    assert_eq!(a.status, StatusCode::CREATED, "{}", a.body);
}

/// Scenario "No value and no accurate in the list".
#[tokio::test]
async fn no_value_and_no_accurate_in_the_list() {
    let mut w = world().await;
    w.app = router(AppState {
        pdf_parsers: vec![PdfParser::Fast, PdfParser::Robust],
        ..test_state(api_pool(), Bounds::default())
    });
    assert_eq!(
        w.start(&w.a, None, body(10)).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(w.rows(&w.a).await, (0, 0));
}

/// Scenario "No value gives accurate", and each value is stored as sent.
#[tokio::test]
async fn no_value_gives_accurate() {
    let w = world().await;
    let (d, r, _) = w.started(&w.a, None, 10).await;
    assert_eq!(parser_of(&w, d, r as i32).await, "accurate");
    for value in ["accurate", "fast", "robust"] {
        let a = w.start(&w.a, None, with_parser(json!(value))).await;
        assert_eq!(a.status, StatusCode::CREATED, "{}", a.body);
        let d: Uuid = a.body["document_id"].as_str().unwrap().parse().unwrap();
        assert_eq!(parser_of(&w, d, 1).await, value);
    }
}

/// Scenario "The next revision holds its own value".
#[tokio::test]
async fn the_next_revision_holds_its_own_value() {
    let w = world().await;
    let (d, _, _) = w.started(&w.a, None, 10).await;
    let a = w.start(&w.a, Some(d), with_parser(json!("robust"))).await;
    assert_eq!(a.status, StatusCode::CREATED, "{}", a.body);
    assert_eq!(a.body["revision"], 2);
    assert_eq!(parser_of(&w, d, 2).await, "robust");
    assert_eq!(parser_of(&w, d, 1).await, "accurate");
}
