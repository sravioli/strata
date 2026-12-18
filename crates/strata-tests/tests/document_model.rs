//! L1 differential test of tech design 0078 (spec revision-lifecycle): each case of
//! `lean/cases/document.json` runs against PostgreSQL, and each value is compared with the model.
//! A claim takes any due job, so the test uses its own database, and before each end of a job
//! only the job of that revision is due.

mod common;

use common::*;
use serde_json::Value;
use std::time::Instant;
use strata::db::job::{ClaimTx, Claimed, End, Finish, end_job};
use strata::db::{POOL_SIZE, POOL_WAIT, Pool, pool, testing::tenant_tx, upload as q};
use strata::extraction::Part;
use strata::parsers::PdfParser;
use strata_core::revision::{Event, FailureClass, RevisionState, revision_step};
use tokio_postgres::Client;
use uuid::Uuid;

struct Db {
    su: Client,
    api: Pool,
    worker: Pool,
    tenant: Uuid,
}

const NEW: q::NewRevision<'static> = q::NewRevision {
    file_name: "a.pdf",
    content_type: "application/pdf",
    size: 10,
    pdf_parser: PdfParser::Accurate,
};

fn class(name: &str) -> FailureClass {
    match name {
        "MalformedFile" => FailureClass::MalformedFile,
        "ExtractionCrash" => FailureClass::ExtractionCrash,
        other => panic!("a class that the bound of 0078 does not have: {other}"),
    }
}

/// `start`: revision 1 makes the document.
async fn start(d: &Db, doc: Option<Uuid>) -> Uuid {
    let tx = tenant_tx(&d.api, d.tenant).await.unwrap();
    match doc {
        None => q::start_document(tx, &NEW).await.unwrap().document_id,
        Some(doc) => {
            q::start_revision(tx, doc, &NEW)
                .await
                .unwrap()
                .unwrap()
                .document_id
        }
    }
}

/// `finish` and `finishTooLarge`, as the finish route writes: only for `AwaitingUpload`.
async fn finish(d: &Db, doc: Uuid, rev: i32, event: Event) {
    let mut tx = tenant_tx(&d.api, d.tenant).await.unwrap();
    let locked = q::lock_revision(&mut tx, doc, rev).await.unwrap().unwrap();
    if locked.revision.state != RevisionState::AwaitingUpload {
        tx.rollback().await.unwrap();
        return;
    }
    let next = revision_step(locked.revision, event);
    q::write_finish(tx, doc, rev, next, locked.slot_id, "\"etag\"", true)
        .await
        .unwrap();
}

/// `extracted` and `extractFailed`: a due job of the revision, its claim, and `end_job`. The
/// test makes the job, so a revision whose job ended can end a job again.
async fn end(d: &Db, doc: Uuid, rev: i32, result: Finish) {
    d.su.execute(
        "update jobs set run_after = now() + interval '1 day' where state = 'Waiting'",
        &[],
    )
    .await
    .unwrap();
    d.su.execute(
        "insert into jobs (tenant_id, kind, document_id, revision, run_after) \
         values ($1, 'ProcessDocument', $2, $3, now() - interval '1 second')",
        &[&d.tenant, &doc, &rev],
    )
    .await
    .unwrap();
    let c = ClaimTx::claim(&d.worker)
        .await
        .unwrap()
        .expect("the due job");
    let claimed: Claimed = c.claimed().clone();
    assert_eq!((claimed.document_id, claimed.revision), (doc, rev));
    c.into_tenant()
        .await
        .unwrap()
        .expect("allow")
        .commit()
        .await
        .unwrap();
    let tx = ClaimTx::resume(&d.worker, &claimed).await.unwrap();
    assert!(matches!(
        end_job(tx, &claimed, result).await.unwrap(),
        End::Done(_)
    ));
}

async fn run(d: &Db, actions: &[Value]) -> Uuid {
    let mut doc = None;
    for a in actions {
        let rev = a["revision"].as_i64().map(|r| r as i32);
        match a["action"].as_str().unwrap() {
            "start" => doc = Some(start(d, doc).await),
            "finish" => finish(d, doc.unwrap(), rev.unwrap(), Event::Finish).await,
            "finishTooLarge" => finish(d, doc.unwrap(), rev.unwrap(), Event::FinishTooLarge).await,
            "extracted" => {
                let no_text = a["no_text"].as_bool().unwrap();
                // The worker gives no part when the text is empty (`Extracted(parts.is_empty())`).
                let parts = if no_text {
                    vec![]
                } else {
                    vec![Part {
                        kind: "page",
                        location: 1,
                        text: "text".into(),
                    }]
                };
                let result = Finish::Extraction(Event::Extracted(no_text), parts);
                end(d, doc.unwrap(), rev.unwrap(), result).await;
            }
            "extractFailed" => {
                let c = class(a["class"].as_str().unwrap());
                end(
                    d,
                    doc.unwrap(),
                    rev.unwrap(),
                    Finish::Extraction(Event::ExtractFailed(c), vec![]),
                )
                .await;
            }
            other => panic!("an action that the model does not have: {other}"),
        }
    }
    doc.expect("each case starts a revision")
}

/// The document in PostgreSQL, in the form of the case file.
async fn read(su: &Client, doc: Uuid) -> Value {
    let revisions: Vec<Value> = su
        .query(
            "select state, retry_mark, error_class, no_text from revisions \
             where document_id = $1 order by revision",
            &[&doc],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| {
            let class: Option<String> = r.get(2);
            serde_json::json!({
                "state": r.get::<_, String>(0),
                "retry_mark": r.get::<_, bool>(1),
                "error_class": class,
                "no_text": r.get::<_, bool>(3),
            })
        })
        .collect();
    let ready: Option<i32> = su
        .query_one(
            "select ready_revision from documents where document_id = $1",
            &[&doc],
        )
        .await
        .unwrap()
        .get(0);
    let texts: Vec<i32> = su
        .query(
            "select distinct revision from text_parts where document_id = $1 order by revision",
            &[&doc],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    serde_json::json!({ "revisions": revisions, "ready_revision": ready, "texts": texts })
}

/// TC-78-01: each case of `lean/cases/document.json` gives in PostgreSQL the document of the model.
#[tokio::test]
async fn each_case_of_the_model_agrees_with_postgresql() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../lean/cases/document.json"
    );
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let cases = cases["cases"].as_array().unwrap();
    let name = new_database(&connect(&superuser()).await).await;
    let su = connect(&config_in("strata", &name)).await;
    let tenant = tenant(&su).await;
    let d = Db {
        su,
        api: pool(config_in("strata_api", &name), POOL_SIZE, POOL_WAIT).unwrap(),
        worker: pool(config_in("strata_worker", &name), POOL_SIZE, POOL_WAIT).unwrap(),
        tenant,
    };
    let started = Instant::now();
    let mut failures = Vec::new();
    for (n, case) in cases.iter().enumerate() {
        let doc = run(&d, case["actions"].as_array().unwrap()).await;
        let got = read(&d.su, doc).await;
        let want = &case["document"];
        for field in ["revisions", "ready_revision", "texts"] {
            if got[field] != want[field] {
                failures.push(format!(
                    "case {n} {}: {field} is {} in PostgreSQL, {} in the model",
                    case["actions"], got[field], want[field]
                ));
            }
        }
    }
    let took = started.elapsed();
    eprintln!("{} cases in {took:?}", cases.len());
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    assert!(
        took.as_secs() < 60,
        "the test took {took:?}, the limit of 0078 is 60 seconds"
    );
}
