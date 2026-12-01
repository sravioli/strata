//! L0 tests of `strata-extract` with the real parsers, outside the sandbox (tech design 0161):
//! `mutool` of the system, and the JRE, PDFBox and PDFium of `.tools/` (`make setup`). The test
//! files are in `crates/strata-tests/fixtures/`.

use strata_extract::{Exit, Paths, PdfParser, run};

fn fixture(name: &str) -> String {
    format!(
        "{}/../strata-tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn extract(parser: PdfParser, name: &str) -> (Exit, Vec<u8>) {
    let tools = format!("{}/../../.tools", env!("CARGO_MANIFEST_DIR"));
    let paths = Paths {
        mutool: strata_extract::MUTOOL.into(),
        input: fixture(name),
        pdfium: format!("{tools}/pdfium"),
        jre: format!("{tools}/jre"),
        pdfbox: format!("{tools}/pdfbox"),
    };
    let bytes = std::fs::read(fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut out = Vec::new();
    (
        run(Some(parser.as_str()), &paths, &bytes[..], &mut out),
        out,
    )
}

fn document(parser: PdfParser, name: &str) -> serde_json::Value {
    let (code, out) = extract(parser, name);
    assert_eq!(code, Exit::Ok, "{parser:?} {name}");
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn the_known_text_of_a_pdf() {
    let expected = serde_json::json!({"format": "pdf", "pages": 2, "blocks": [
        {"kind": "page", "index": 1, "text": "alpha page one"},
        {"kind": "page", "index": 2, "text": "bravo page two"},
    ]});
    for p in PdfParser::ALL {
        assert_eq!(document(p, "two-pages.pdf"), expected, "{p:?}");
    }
}

#[test]
fn a_scanned_pdf_with_no_text_gives_no_blocks() {
    for p in PdfParser::ALL {
        assert_eq!(
            document(p, "scan-no-text.pdf"),
            serde_json::json!({"format": "pdf", "pages": 1, "blocks": []}),
            "{p:?}"
        );
    }
}

#[test]
fn a_pdf_with_only_an_owner_password_opens() {
    for p in PdfParser::ALL {
        assert_eq!(
            document(p, "owner-password.pdf"),
            document(p, "two-pages.pdf"),
            "{p:?}"
        );
    }
}

#[test]
fn a_pdf_with_a_user_password_is_an_encrypted_file() {
    for p in PdfParser::ALL {
        assert_eq!(
            extract(p, "user-password.pdf"),
            (Exit::EncryptedFile, Vec::new()),
            "{p:?}"
        );
    }
}

#[test]
fn a_pdf_with_a_broken_structure_is_a_malformed_file() {
    for p in PdfParser::ALL {
        assert_eq!(
            extract(p, "broken.pdf"),
            (Exit::MalformedFile, Vec::new()),
            "{p:?}"
        );
    }
}

#[test]
fn a_zip_archive_with_the_name_report_pdf_is_not_a_pdf() {
    for p in PdfParser::ALL {
        assert_eq!(
            extract(p, "report.pdf"),
            (Exit::UnsupportedFormat, Vec::new()),
            "{p:?}"
        );
    }
}

/// TC-161-03 outside the sandbox: each parser gives the soft hyphen, the bidi mark and the
/// control character of `marks.pdf`, and `clean` removes them or makes them a space.
#[test]
fn no_bidi_mark_control_character_or_soft_hyphen() {
    for p in PdfParser::ALL {
        let text = document(p, "marks.pdf")["blocks"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(text.contains("example text"), "{p:?}: {text:?}");
        assert!(text.contains("charlie delta"), "{p:?}: {text:?}");
        for c in ['\u{ad}', '\u{200f}', '\u{7}'] {
            assert!(!text.contains(c), "{p:?}: {text:?}");
        }
    }
}
