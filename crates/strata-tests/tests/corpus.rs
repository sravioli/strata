//! The check of the hostile-input corpus (tech design 0048, spec hostile-input-corpus): each file
//! of `scripts/hostile-corpus.py` runs in the sandbox of the worker, with the limits of 0007,
//! through `Sandbox::run` and `extraction::outcome`, the code that the worker calls. It runs in
//! the delegated cgroup of `scripts/in-cgroup.sh` (`make corpus`). It never skips.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use common::*;
use serde_json::Value;
use strata::extraction::{Outcome, outcome};
use strata::parsers::PdfParser;
use strata::sandbox::{LIMITS, Sandbox};

/// The most sandboxes at one time: each can use 1 GB of memory (0048).
const MAX_RUNS: usize = 4;

/// The classes of 0007 for a reason in the file, except `ExtractionCrash`.
const CLASSES: [&str; 7] = [
    "ExtractionTimeout",
    "ExtractionMemory",
    "ExtractionOutputTooLarge",
    "ArchiveTooLarge",
    "UnsupportedFormat",
    "EncryptedFile",
    "MalformedFile",
];

fn corpus_dir() -> PathBuf {
    std::env::var_os("STRATA_CORPUS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            format!("{}/../../target/hostile-corpus", env!("CARGO_MANIFEST_DIR")).into()
        })
}

fn entries() -> Vec<Value> {
    let path = format!("{}/corpus/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let manifest: Value = serde_json::from_str(&text).unwrap();
    manifest["entries"].as_array().unwrap().clone()
}

fn field<'a>(entry: &'a Value, key: &str) -> &'a str {
    entry[key]
        .as_str()
        .unwrap_or_else(|| panic!("{}: no {key}", entry["name"]))
}

fn expected(entry: &Value) -> BTreeSet<String> {
    entry["expect"]
        .as_array()
        .unwrap_or_else(|| panic!("{}: no expect", entry["name"]))
        .iter()
        .map(|r| r.as_str().unwrap().to_owned())
        .collect()
}

/// The result of a run in the words of the manifest: `text` when the extraction succeeds (H2 of
/// 0048), also with no text, or the name of a class. With `contains`, the text must hold it.
fn result(out: &Outcome, contains: Option<&str>) -> String {
    match out {
        Outcome::Text(_, parts) if parts.is_empty() && contains.is_some() => "NoText".into(),
        Outcome::Text(_, parts) => match contains {
            Some(c) if !parts.iter().any(|p| p.text.contains(c)) => {
                format!("text without {c:?}")
            }
            _ => "text".into(),
        },
        Outcome::Failed(class) => format!("{class:?}"),
        Outcome::SandboxFailure => "SandboxFailure".into(),
        Outcome::Cancelled => "Cancelled".into(),
    }
}

/// TC-48-01: each entry is complete, no entry expects `ExtractionCrash`, and each class of 0007
/// for a reason in the file has an entry.
fn check_manifest(entries: &[Value]) {
    let mut permitted = BTreeSet::new();
    for e in entries {
        for key in [
            "name",
            "tc",
            "category",
            "format",
            "content_type",
            "file_name",
            "stops",
        ] {
            assert!(!field(e, key).is_empty(), "{}: empty {key}", e["name"]);
        }
        let expect = expected(e);
        assert!(!expect.is_empty(), "{}: empty expect", e["name"]);
        assert!(
            !expect.contains("ExtractionCrash"),
            "{}: expects a crash",
            e["name"]
        );
        permitted.extend(expect);
    }
    for class in CLASSES {
        assert!(permitted.contains(class), "no entry permits {class}");
    }
}

/// Each entry, with each parser for a PDF, gives a result that its entry permits. A crash, or a
/// class that the entry does not permit, fails the check with one line for each run: the entry,
/// the parser and the class. The test cases are the entries of `corpus/manifest.json` with their
/// `tc`: TC-48-01, TC-48-02, TC-48-03, TC-48-04, TC-48-05, TC-48-06, TC-48-07, TC-48-08,
/// TC-48-09, TC-48-10 and TC-48-11.
#[tokio::test(flavor = "multi_thread")]
async fn each_corpus_file_gives_a_result_that_its_entry_permits() {
    let entries = entries();
    check_manifest(&entries);
    let dir = corpus_dir();
    let sandbox = Arc::new(sandbox(&strata_extract(), None, LIMITS));
    let mut runs = Vec::new();
    for e in &entries {
        let name = field(e, "name").to_owned();
        let path = dir.join(&name);
        let bytes = std::fs::read(&path).unwrap_or_else(|err| {
            panic!(
                "{}: {err}: run scripts/hostile-corpus.py (make corpus)",
                path.display()
            )
        });
        let csv = strata_extract::csv_hint(field(e, "content_type"), field(e, "file_name"));
        let parsers: &[PdfParser] = match field(e, "format") {
            "pdf" => &PdfParser::ALL,
            _ => &[PdfParser::Accurate],
        };
        let bytes = Arc::new(bytes);
        for &parser in parsers {
            runs.push((name.clone(), parser, csv, bytes.clone(), e.clone()));
        }
    }
    let width = MAX_RUNS.min(std::thread::available_parallelism().map_or(1, |n| n.get()));
    let mut failures = Vec::new();
    let mut set = tokio::task::JoinSet::new();
    let mut runs = runs.into_iter();
    loop {
        while set.len() < width
            && let Some((name, parser, csv, bytes, entry)) = runs.next()
        {
            let sandbox: Arc<Sandbox> = sandbox.clone();
            set.spawn(async move {
                let run = sandbox
                    .run(&bytes, parser, csv, std::future::pending())
                    .await;
                let got = result(&outcome(run), entry["contains"].as_str());
                (name, parser, got, expected(&entry))
            });
        }
        let Some(done) = set.join_next().await else {
            break;
        };
        let (name, parser, got, expect) = done.unwrap();
        if !expect.contains(&got) {
            failures.push(format!(
                "{name} with {}: {got}, permitted {expect:?}",
                parser.as_str()
            ));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// TC-48-11: a result that the entry does not permit names the entry, the parser and the class.
#[test]
fn a_result_that_the_entry_does_not_permit_is_named() {
    let entry = serde_json::json!({"name": "x.pdf", "expect": ["text"], "contains": "alpha"});
    let crash = Outcome::Failed(strata_core::revision::FailureClass::ExtractionCrash);
    let got = result(&crash, entry["contains"].as_str());
    assert_eq!(got, "ExtractionCrash");
    assert!(!expected(&entry).contains(&got));
    let wrong = Outcome::Text("pdf", Vec::new());
    assert_eq!(result(&wrong, Some("alpha")), "NoText");
}
