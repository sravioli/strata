//! The extraction of one file in the sandbox of tech design 0007, and the check of its output.

use serde::Deserialize;
use strata_core::revision::FailureClass;
use strata_extract::Exit;

use crate::sandbox::{Run, Stop};

/// The maximum size of a text part (0049). A `tsvector` of this size stays far below the limits
/// of PostgreSQL.
pub const MAX_PART: usize = 64 * 1024;

/// The location kind of each format (design 0102).
const KINDS: [(&str, &str); 5] = [
    ("pdf", "page"),
    ("docx", "section"),
    ("pptx", "slide"),
    ("xlsx", "sheet"),
    ("csv", "section"),
];

/// One text part of a revision: the location of its block, and at most `MAX_PART` bytes of text.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    /// `page`, `section`, `slide` or `sheet`.
    pub kind: &'static str,
    /// The number of the location, from 1.
    pub location: u32,
    pub text: String,
}

/// The result of one run, for the transaction that ends the job.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The format of the output and the text of the file. No part is the class `NoText` (0007).
    Text(&'static str, Vec<Part>),
    /// A class of 0007 for the revision.
    Failed(FailureClass),
    /// nsjail could not start the sandbox: a normal failure of the job, with no change to the
    /// revision (owner, 2026-11-22).
    SandboxFailure,
    /// The lease is lost: nothing writes a result.
    Cancelled,
}

/// The exit class of a stop, for the span and the metric of an extraction (0133).
pub fn class(stop: &Stop) -> &'static str {
    match stop {
        Stop::Memory => "Memory",
        Stop::OutputTooLarge => "OutputTooLarge",
        Stop::Timeout => "Timeout",
        Stop::Cancelled => "Cancelled",
        Stop::SandboxFailure => "SandboxFailure",
        Stop::Crash => "Crash",
        Stop::Exit(code) => match Exit::from_code(*code) {
            Some(Exit::Ok) => "Ok",
            Some(Exit::UnsupportedFormat) => "UnsupportedFormat",
            Some(Exit::EncryptedFile) => "EncryptedFile",
            Some(Exit::MalformedFile) => "MalformedFile",
            Some(Exit::OutputTooLarge) => "ExitOutputTooLarge",
            Some(Exit::ArchiveTooLarge) => "ArchiveTooLarge",
            Some(Exit::MemoryLimit) => "ExitMemory",
            Some(Exit::Crash) | None => "ExitCrash",
        },
    }
}

/// The map from each stop of a run to its result (0007, and the task 1.2 of #49).
pub fn outcome(run: Run) -> Outcome {
    use FailureClass::*;
    match run.stop {
        Stop::Memory => Outcome::Failed(ExtractionMemory),
        Stop::OutputTooLarge => Outcome::Failed(ExtractionOutputTooLarge),
        Stop::Timeout => Outcome::Failed(ExtractionTimeout),
        Stop::Cancelled => Outcome::Cancelled,
        Stop::SandboxFailure => Outcome::SandboxFailure,
        Stop::Crash => Outcome::Failed(ExtractionCrash),
        Stop::Exit(code) => match Exit::from_code(code) {
            Some(Exit::Ok) => match check(&run.output) {
                Some((format, parts)) => Outcome::Text(format, parts),
                None => Outcome::Failed(InvalidOutput),
            },
            Some(Exit::UnsupportedFormat) => Outcome::Failed(UnsupportedFormat),
            Some(Exit::EncryptedFile) => Outcome::Failed(EncryptedFile),
            Some(Exit::MalformedFile) => Outcome::Failed(MalformedFile),
            Some(Exit::OutputTooLarge) => Outcome::Failed(ExtractionOutputTooLarge),
            Some(Exit::ArchiveTooLarge) => Outcome::Failed(ArchiveTooLarge),
            Some(Exit::MemoryLimit) => Outcome::Failed(ExtractionMemory),
            // A code that `strata-extract` does not give is a crash too.
            Some(Exit::Crash) | None => Outcome::Failed(ExtractionCrash),
        },
    }
}

/// The output of `strata-extract` (0049). Each field that is not in the list fails the check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    format: String,
    count: u32,
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    kind: String,
    index: u32,
    text: String,
}

/// The check of E6 of 0007: the output is untrusted input. It must be JSON with the fields of the
/// format, valid UTF-8 (`serde_json` rejects other bytes), one of the formats of design 0102, and
/// each block a location of the kind of its format, in order, with no NUL character. `None` is
/// the result `InvalidOutput`. The caller checks the size.
pub fn check(output: &[u8]) -> Option<(&'static str, Vec<Part>)> {
    let output: Output = serde_json::from_slice(output).ok()?;
    let (format, kind) = KINDS.into_iter().find(|(f, _)| *f == output.format)?;
    let mut last = 0;
    let mut parts = Vec::new();
    for block in output.blocks {
        let in_order = last < block.index && block.index <= output.count;
        if block.kind != kind || !in_order || block.text.contains('\0') {
            return None;
        }
        last = block.index;
        parts.extend(split(&block.text).into_iter().map(|text| Part {
            kind,
            location: block.index,
            text: text.to_owned(),
        }));
    }
    Some((format, parts))
}

/// The parts of a block (0049): a cut at the last whitespace before `MAX_PART`, or at the last
/// start of a UTF-8 character before `MAX_PART` when the block has no whitespace there. The parts,
/// in order, are the text of the block.
pub fn split(mut text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    while text.len() > MAX_PART {
        let head = &text[..text.floor_char_boundary(MAX_PART)];
        let cut = head
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(head.len(), |(i, c)| i + c.len_utf8());
        let (part, rest) = text.split_at(cut);
        parts.push(part);
        text = rest;
    }
    if !text.is_empty() {
        parts.push(text);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(stop: Stop, output: &[u8]) -> Outcome {
        outcome(Run {
            stop,
            output: output.to_vec(),
        })
    }

    #[test]
    fn each_stop_gives_one_result() {
        use FailureClass::*;
        let text = br#"{"format":"pdf","count":1,"blocks":[{"kind":"page","index":1,"text":"a"}]}"#;
        assert_eq!(
            run(Stop::Exit(0), text),
            Outcome::Text(
                "pdf",
                vec![Part {
                    kind: "page",
                    location: 1,
                    text: "a".into()
                }]
            )
        );
        assert_eq!(run(Stop::Exit(0), b"{}"), Outcome::Failed(InvalidOutput));
        // A memory stop wins over valid output (task 1.2 of #49).
        assert_eq!(run(Stop::Memory, text), Outcome::Failed(ExtractionMemory));
        let cases = [
            (
                Stop::OutputTooLarge,
                Outcome::Failed(ExtractionOutputTooLarge),
            ),
            (Stop::Timeout, Outcome::Failed(ExtractionTimeout)),
            (Stop::Crash, Outcome::Failed(ExtractionCrash)),
            (Stop::Cancelled, Outcome::Cancelled),
            (Stop::SandboxFailure, Outcome::SandboxFailure),
            (
                Stop::Exit(Exit::UnsupportedFormat.code()),
                Outcome::Failed(UnsupportedFormat),
            ),
            (
                Stop::Exit(Exit::EncryptedFile.code()),
                Outcome::Failed(EncryptedFile),
            ),
            (
                Stop::Exit(Exit::MalformedFile.code()),
                Outcome::Failed(MalformedFile),
            ),
            (
                Stop::Exit(Exit::OutputTooLarge.code()),
                Outcome::Failed(ExtractionOutputTooLarge),
            ),
            (
                Stop::Exit(Exit::ArchiveTooLarge.code()),
                Outcome::Failed(ArchiveTooLarge),
            ),
            (
                Stop::Exit(Exit::MemoryLimit.code()),
                Outcome::Failed(ExtractionMemory),
            ),
            (
                Stop::Exit(Exit::Crash.code()),
                Outcome::Failed(ExtractionCrash),
            ),
            (Stop::Exit(1), Outcome::Failed(ExtractionCrash)),
        ];
        for (stop, expected) in cases {
            assert_eq!(run(stop, text), expected, "{stop:?}");
        }
    }

    fn invalid(output: &[u8]) {
        assert_eq!(check(output), None, "{}", String::from_utf8_lossy(output));
    }

    #[test]
    fn valid_output_gives_one_part_for_each_page() {
        let parts = check(br#"{"format":"pdf","count":3,"blocks":[{"kind":"page","index":1,"text":"a"},{"kind":"page","index":3,"text":"c"}]}"#);
        assert_eq!(
            parts,
            Some((
                "pdf",
                vec![
                    Part {
                        kind: "page",
                        location: 1,
                        text: "a".into()
                    },
                    Part {
                        kind: "page",
                        location: 3,
                        text: "c".into()
                    }
                ]
            ))
        );
        assert_eq!(
            check(br#"{"format":"pdf","count":1,"blocks":[]}"#),
            Some(("pdf", vec![]))
        );
    }

    /// Each format of design 0102 gives the kind of its locations.
    #[test]
    fn each_format_has_the_kind_of_its_locations() {
        for (format, kind) in KINDS {
            let output = serde_json::json!({"format": format, "count": 2, "blocks": [{"kind": kind, "index": 2, "text": "a"}]});
            let (f, parts) = check(output.to_string().as_bytes()).unwrap();
            assert_eq!((f, parts[0].kind, parts[0].location), (format, kind, 2));
        }
    }

    /// Scenario "A kind that is not the kind of the format".
    #[test]
    fn a_kind_that_is_not_the_kind_of_the_format() {
        invalid(br#"{"format":"docx","count":1,"blocks":[{"kind":"page","index":1,"text":"a"}]}"#);
        invalid(br#"{"format":"csv","count":1,"blocks":[{"kind":"sheet","index":1,"text":"a"}]}"#);
        invalid(br#"{"format":"odt","count":1,"blocks":[]}"#);
    }

    /// Scenario "Each form of output that fails the check".
    #[test]
    fn each_form_of_output_that_fails_the_check() {
        invalid(b"not json");
        invalid(b"");
        invalid(br#"{"format":"pdf","count":1}"#);
        invalid(br#"{"format":"pdf","blocks":[]}"#);
        invalid(br#"{"format":"pdf","count":1,"blocks":[{"kind":"page","index":1}]}"#);
        invalid(b"{\"format\":\"pdf\",\"pages\":1,\"blocks\":[{\"kind\":\"page\",\"index\":1,\"text\":\"\xff\xfe\"}]}");
        invalid(br#"{"format":"pdf","count":1,"blocks":[{"kind":"page","index":0,"text":"a"}]}"#);
    }

    #[test]
    fn other_output_that_fails_the_check() {
        invalid(br#"{"format":"pdf","pages":1,"blocks":[]}"#);
        invalid(br#"{"format":"pdf","count":1,"blocks":[],"path":"/etc"}"#);
        invalid(br#"{"format":"pdf","count":1,"blocks":[{"kind":"sheet","index":1,"text":"a"}]}"#);
        invalid(br#"{"format":"pdf","count":1,"blocks":[{"kind":"page","index":2,"text":"a"}]}"#);
        invalid(br#"{"format":"pdf","count":2,"blocks":[{"kind":"page","index":2,"text":"a"},{"kind":"page","index":1,"text":"b"}]}"#);
        invalid(
            br#"{"format":"pdf","count":1,"blocks":[{"kind":"page","index":1,"text":"a\u0000"}]}"#,
        );
        invalid(br#"{"format":"pdf","count":-1,"blocks":[]}"#);
    }

    /// Scenario "A page of 200 KB goes in four parts".
    #[test]
    fn a_page_of_200_kb_goes_in_four_parts() {
        let page = "word ".repeat(200 * 1024 / 5);
        let output = serde_json::json!({"format": "pdf", "count": 1, "blocks": [{"kind": "page", "index": 1, "text": page}]});
        let (_, parts) = check(output.to_string().as_bytes()).unwrap();
        assert_eq!(parts.len(), 4);
        assert!(
            parts
                .iter()
                .all(|p| p.text.len() <= MAX_PART && p.location == 1)
        );
        assert!(parts[..3].iter().all(|p| p.text.ends_with(' ')));
        assert_eq!(
            parts.iter().map(|p| p.text.as_str()).collect::<String>(),
            page
        );
    }

    /// Scenario "A block with no whitespace".
    #[test]
    fn a_block_with_no_whitespace() {
        let block = "é".repeat(100 * 1024 / 2) + "a";
        let parts = split(&block);
        assert_eq!(parts.len(), 2);
        assert!(parts.iter().all(|p| p.len() <= MAX_PART));
        assert_eq!(parts.concat(), block);
    }

    #[test]
    fn a_block_of_64_kb_is_one_part() {
        let block = "a".repeat(MAX_PART);
        assert_eq!(split(&block), vec![block.as_str()]);
        assert!(split("").is_empty());
    }
}
