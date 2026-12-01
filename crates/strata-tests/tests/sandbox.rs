//! L1 tests of the sandbox (spec extraction-sandbox): nsjail with the configuration of the
//! worker, around the real `strata-extract` or around the test program `hostile-extract`.
//! They run in the delegated cgroup of `scripts/in-cgroup.sh` (`make l1`).

mod common;

use std::time::Duration;

use common::*;
use strata::extraction::{Outcome, Part, outcome};
use strata::parsers::PdfParser;
use strata::sandbox::{LIMITS, Limits, Run, Stop};
use strata_core::revision::FailureClass;

/// The limits of 0007, with a wall-clock limit that a test can wait for.
const SHORT: Limits = Limits {
    wall: Duration::from_secs(3),
    cpu: Duration::from_secs(3),
    ..LIMITS
};

async fn hostile_run(input: &str, limits: Limits) -> Run {
    sandbox(&hostile(), None, limits)
        .run(
            input.as_bytes(),
            PdfParser::Accurate,
            false,
            std::future::pending(),
        )
        .await
}

fn lines(run: &Run) -> Vec<String> {
    String::from_utf8_lossy(&run.output)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Task 3.1: the PDF of two pages gives its JSON in the sandbox.
#[tokio::test]
async fn strata_extract_gives_the_text_of_a_pdf_in_the_sandbox() {
    let pdf = std::fs::read(format!(
        "{}/fixtures/two-pages.pdf",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let run = sandbox(&strata_extract(), None, LIMITS)
        .run(&pdf, PdfParser::Accurate, false, std::future::pending())
        .await;
    assert_eq!(
        run.stop,
        Stop::Exit(0),
        "{}",
        String::from_utf8_lossy(&run.output)
    );
    assert_eq!(
        outcome(run),
        Outcome::Text(
            "pdf",
            vec![
                Part {
                    kind: "page",
                    location: 1,
                    text: "alpha page one".into()
                },
                Part {
                    kind: "page",
                    location: 2,
                    text: "bravo page two".into()
                },
            ]
        )
    );
}

/// TC-7-01
#[tokio::test]
async fn no_network() {
    let run = hostile_run("network", SHORT).await;
    assert_eq!(run.stop, Stop::Exit(0));
    let lines = lines(&run);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines.iter().all(|l| l.ends_with(" error")), "{lines:?}");
}

/// TC-7-02
#[tokio::test]
async fn no_environment_and_no_secrets() {
    let worker_file = format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"));
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
    let input =
        format!("environment {worker_file} {home} /etc/passwd /etc/shadow /proc/self/environ");
    let run = hostile_run(&input, SHORT).await;
    assert_eq!(run.stop, Stop::Exit(0));
    let lines = lines(&run);
    // The coverage runtime of an instrumented build sets this name in the process itself.
    let names: Vec<&str> = lines[0]
        .trim_start_matches("variables ")
        .split(',')
        .filter(|n| !n.is_empty() && *n != "__LLVM_PROFILE_RT_INIT_ONCE")
        .collect();
    assert!(names.is_empty(), "variables in the sandbox: {names:?}");
    let root: Vec<&str> = lines[1].trim_start_matches("root ").split(',').collect();
    for entry in &root {
        assert!(
            // The mounts of the run of `accurate`: its file, and `mutool` in `usr`.
            ["lib", "lib64", "usr", "etc", "strata-extract", "in.pdf"].contains(entry),
            "{root:?}"
        );
    }
    let reads: Vec<_> = lines.iter().filter(|l| l.starts_with("read ")).collect();
    assert_eq!(reads.len(), 5, "{lines:?}");
    assert!(reads.iter().all(|l| l.ends_with(" error")), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "write error");
}

/// TC-7-05
#[tokio::test]
async fn more_than_1_gb_of_memory() {
    let run = hostile_run(
        "memory",
        Limits {
            wall: Duration::from_secs(30),
            ..LIMITS
        },
    )
    .await;
    assert_eq!(run.stop, Stop::Memory);
    assert_eq!(
        outcome(run),
        Outcome::Failed(FailureClass::ExtractionMemory)
    );
}

/// Scenario "The kernel stops the child of the process for memory".
#[tokio::test]
async fn the_kernel_stops_the_child_of_the_process_for_memory() {
    // A cgroup of this test only, so that the test can see that the run leaves no cgroup.
    let base = std::path::PathBuf::from(std::env::var(strata::sandbox::CGROUP).expect("make l1"));
    let _ = sandbox(&hostile(), None, SHORT); // the controllers of the base cgroup
    let own = base.join(unique("test"));
    std::fs::create_dir(&own).unwrap();
    let s = sandbox(
        &hostile(),
        Some(&own),
        Limits {
            wall: Duration::from_secs(30),
            ..LIMITS
        },
    );
    let run = s
        .run(
            b"memory-child",
            PdfParser::Accurate,
            false,
            std::future::pending(),
        )
        .await;
    let printed = String::from_utf8_lossy(&run.output).into_owned();
    assert_eq!(run.stop, Stop::Memory, "{printed}");
    let left: Vec<_> = std::fs::read_dir(&own)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    assert!(left.is_empty(), "{left:?}");
    std::fs::remove_dir(&own).unwrap();
}

/// TC-7-06
#[tokio::test]
async fn more_than_50_mb_of_output() {
    let run = hostile_run("output", SHORT).await;
    assert_eq!(run.stop, Stop::OutputTooLarge);
    assert_eq!(run.output.len() as u64, LIMITS.output + 1);
    assert_eq!(
        outcome(run),
        Outcome::Failed(FailureClass::ExtractionOutputTooLarge)
    );
}

/// TC-49-10
#[tokio::test]
async fn each_io_uring_call_fails() {
    let run = hostile_run("io_uring", SHORT).await;
    assert_eq!(run.stop, Stop::Exit(0));
    assert_eq!(
        lines(&run),
        [
            "io_uring_setup -1 1",
            "io_uring_enter -1 1",
            "io_uring_register -1 1"
        ]
    );
}

/// The wall-clock limit stops a process that runs with no end.
#[tokio::test]
async fn the_time_limit_stops_the_process() {
    let start = std::time::Instant::now();
    let run = hostile_run("forever", SHORT).await;
    assert_eq!(run.stop, Stop::Timeout);
    assert!(
        start.elapsed() < Duration::from_secs(15),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn a_crash_and_output_that_fails_the_check() {
    let crash = hostile_run("crash", SHORT).await;
    assert_eq!(crash.stop, Stop::Crash);
    let invalid = hostile_run("invalid", SHORT).await;
    assert_eq!(
        outcome(invalid),
        Outcome::Failed(FailureClass::InvalidOutput)
    );
}

/// A run that the caller stops writes no result.
#[tokio::test]
async fn a_cancelled_run_stops() {
    let s = sandbox(
        &hostile(),
        None,
        Limits {
            wall: Duration::from_secs(60),
            ..LIMITS
        },
    );
    let run = s
        .run(
            b"forever",
            PdfParser::Accurate,
            false,
            tokio::time::sleep(Duration::from_millis(300)),
        )
        .await;
    assert_eq!(run.stop, Stop::Cancelled);
    assert_eq!(outcome(run), Outcome::Cancelled);
}

/// A binary that nsjail cannot start: a failure of the sandbox, not of the file.
#[tokio::test]
async fn nsjail_cannot_start_the_sandbox() {
    let not_a_program =
        std::path::PathBuf::from(format!("{}/fixtures/README.md", env!("CARGO_MANIFEST_DIR")));
    let run = sandbox(&not_a_program, None, SHORT)
        .run(b"x", PdfParser::Accurate, false, std::future::pending())
        .await;
    assert_eq!(run.stop, Stop::SandboxFailure);
    assert_eq!(outcome(run), Outcome::SandboxFailure);
}

/// Scenario "The file goes after a stop at a limit": a run of `accurate` that stops at the time
/// limit leaves no file in the input folder.
#[tokio::test]
async fn the_file_goes_after_a_stop_at_a_limit() {
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(unique("strata-input"));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let run = sandbox_in(&hostile(), None, SHORT, &dir)
        .run(
            b"forever",
            PdfParser::Accurate,
            false,
            std::future::pending(),
        )
        .await;
    assert_eq!(run.stop, Stop::Timeout);
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert!(left.is_empty(), "{left:?}");
    std::fs::remove_dir(&dir).unwrap();
}

/// A new input folder with mode 0700, so that a test can see each file of its runs.
fn own_input_dir() -> std::path::PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(unique("strata-input"));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    dir
}

fn files_in(dir: &std::path::Path) -> Vec<std::fs::DirEntry> {
    std::fs::read_dir(dir).unwrap().flatten().collect()
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn two_pages() -> Outcome {
    Outcome::Text(
        "pdf",
        vec![
            Part {
                kind: "page",
                location: 1,
                text: "alpha page one".into(),
            },
            Part {
                kind: "page",
                location: 2,
                text: "bravo page two".into(),
            },
        ],
    )
}

/// TC-161-10: `mutool` reads the file at `/in.pdf`, a write to `/in.pdf` fails, and the file goes
/// after the run.
#[tokio::test]
async fn tc_161_10_the_file_of_accurate() {
    let dir = own_input_dir();
    let input = b"%PDF- write-input and more bytes";
    let run = sandbox_in(&hostile(), None, SHORT, &dir)
        .run(input, PdfParser::Accurate, false, std::future::pending())
        .await;
    assert_eq!(run.stop, Stop::Exit(0));
    assert_eq!(
        lines(&run),
        [
            format!("read /in.pdf Ok({})", input.len()),
            "write error".into()
        ]
    );
    assert!(files_in(&dir).is_empty());
    let run = sandbox_in(&strata_extract(), None, LIMITS, &dir)
        .run(
            &fixture("two-pages.pdf"),
            PdfParser::Accurate,
            false,
            std::future::pending(),
        )
        .await;
    assert_eq!(outcome(run), two_pages());
    assert!(files_in(&dir).is_empty());
    std::fs::remove_dir(&dir).unwrap();
}

/// TC-161-11: a run of `robust` has `pids.max` 16 and only `LD_LIBRARY_PATH`. A run of `accurate`
/// or `fast` keeps `pids.max` 2 and an empty environment. The text of a real run of `robust`
/// holds no line of the JVM.
#[tokio::test]
async fn tc_161_11_the_process_limit_and_the_variable_of_robust() {
    let s = sandbox(&hostile(), None, SHORT);
    for parser in PdfParser::ALL {
        let threads = s
            .run(b"%PDF- threads", parser, false, std::future::pending())
            .await;
        assert_eq!(threads.stop, Stop::Exit(0), "{parser:?}");
        let started: usize = lines(&threads)[0]
            .trim_start_matches("threads ")
            .parse()
            .unwrap();
        let vars = s
            .run(b"%PDF- variables", parser, false, std::future::pending())
            .await;
        assert_eq!(vars.stop, Stop::Exit(0), "{parser:?}");
        // The coverage runtime of an instrumented build sets this name in the process itself.
        let vars: Vec<String> = lines(&vars)
            .into_iter()
            .filter(|l| !l.starts_with("__LLVM_PROFILE_RT_INIT_ONCE="))
            .collect();
        if parser == PdfParser::Robust {
            assert_eq!(started, 10, "{parser:?}");
            assert_eq!(vars, ["LD_LIBRARY_PATH=/jre/lib:/jre/lib/server"]);
        } else {
            // pids.max 2: the main thread and at most one more.
            assert!(started < 10, "{parser:?}: {started}");
            assert!(vars.is_empty(), "{parser:?}: {vars:?}");
        }
    }
    // A file that is not PDF gets no parser: `pids.max` 2 and an empty environment, also with
    // `robust` (design 0102).
    let threads = s
        .run(b"threads", PdfParser::Robust, false, std::future::pending())
        .await;
    let started: usize = lines(&threads)[0]
        .trim_start_matches("threads ")
        .parse()
        .unwrap();
    assert!(started < 10, "{started}");
    let vars = s
        .run(
            b"variables",
            PdfParser::Robust,
            false,
            std::future::pending(),
        )
        .await;
    assert!(
        lines(&vars)
            .iter()
            .all(|l| l.starts_with("__LLVM_PROFILE_RT_INIT_ONCE=")),
        "{:?}",
        lines(&vars)
    );
    let run = sandbox(&strata_extract(), None, LIMITS)
        .run(
            &fixture("two-pages.pdf"),
            PdfParser::Robust,
            false,
            std::future::pending(),
        )
        .await;
    assert_eq!(outcome(run), two_pages());
}
