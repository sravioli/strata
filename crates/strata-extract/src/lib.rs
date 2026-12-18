//! The extraction process of tech design 0007: the file on standard input, one JSON document of
//! tech design 0049 on standard output, or a class as a fixed exit code.
//!
//! The first argument is the value `pdf_parser` of the revision (tech design 0161). The optional
//! second argument `csv` is the CSV hint of design 0102. The value selects the parser of a PDF: `mutool` for `accurate`, PDFium in this process for `fast`, and PDFBox on the
//! JRE for `robust`. The process runs in nsjail as PID 1, with `pids.max` 2 (16 for `robust`).
//! Thus it uses one thread: it writes the bytes to the parser, closes the pipe, and then reads the
//! output (each parser reads all of its input before it writes). The worker (crate `strata`) maps
//! the exit codes to the classes of 0007.

use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};

mod archive;
mod delimited;
mod docx;
#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
mod pptx;
mod xlsx;
mod xml;

pub use archive::MAX_EXPANDED;
pub use delimited::csv_hint;

/// The maximum size of a file (ADR 0005). The worker sends at most this many bytes.
pub const MAX_INPUT: u64 = 100 * 1024 * 1024;
/// The output limit of 0007. The worker also stops the process at this limit.
pub const MAX_OUTPUT: u64 = 50 * 1024 * 1024;
/// The path of `mutool` inside the sandbox. The worker mounts the pinned build of `STRATA_MUTOOL`
/// here (tech design 193).
pub const MUTOOL: &str = "/usr/bin/mutool";
/// The flags of the JVM of `robust` (0161).
pub const JVM_FLAGS: [&str; 8] = [
    "-Xmx640m",
    "-Xss1m",
    "-XX:+UseSerialGC",
    "-XX:CICompilerCount=2",
    "-XX:ReservedCodeCacheSize=64m",
    "-XX:-UsePerfData",
    "-Xlog:disable",
    "-Xlog:all=off",
];

/// The value `pdf_parser`. Each value names what the tenant gets, not the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfParser {
    /// MuPDF (`mutool`).
    Accurate,
    /// PDFium.
    Fast,
    /// Apache PDFBox.
    Robust,
}

impl PdfParser {
    pub const ALL: [PdfParser; 3] = [Self::Accurate, Self::Fast, Self::Robust];

    /// The text of the value, as in the API, in the column `revisions.pdf_parser` and in the
    /// argument of this process.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accurate => "accurate",
            Self::Fast => "fast",
            Self::Robust => "robust",
        }
    }

    /// The value of an exact text, or `None`.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// The paths of the parsers. `SANDBOX` holds the paths in the file system of the sandbox. The L0
/// tests give the paths of the system.
#[derive(Clone, Debug)]
pub struct Paths {
    /// `mutool` of `accurate`.
    pub mutool: String,
    /// The file that `mutool` reads: the same bytes as standard input (`mutool` cannot read a pipe).
    pub input: String,
    /// The folder of `libpdfium.so` of `fast`.
    pub pdfium: String,
    /// The folder of the JRE of `robust`.
    pub jre: String,
    /// The folder of `pdfbox-app.jar` and of the folder `classes` of `robust`.
    pub pdfbox: String,
}

impl Paths {
    /// The mounts of the sandbox of the crate `strata`.
    pub fn sandbox() -> Self {
        Paths {
            mutool: MUTOOL.into(),
            input: "/in.pdf".into(),
            pdfium: "/pdfium".into(),
            jre: "/jre".into(),
            pdfbox: "/pdfbox".into(),
        }
    }
}

/// The exit codes of `strata-extract`. Each is below 128 and is not 255, so it is different from
/// a stop on a signal (128 + the signal) and from a failure of nsjail (255).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Exit {
    /// The JSON document is on standard output.
    Ok = 0,
    UnsupportedFormat = 10,
    EncryptedFile = 11,
    MalformedFile = 12,
    OutputTooLarge = 13,
    ArchiveTooLarge = 14,
    /// The heap of the JVM of `robust` is full: the memory limit of that parser (0161).
    MemoryLimit = 15,
    /// The parser stopped on a signal or did not start, or the input was above the limit.
    Crash = 20,
}

impl Exit {
    pub const ALL: [Exit; 8] = [
        Exit::Ok,
        Exit::UnsupportedFormat,
        Exit::EncryptedFile,
        Exit::MalformedFile,
        Exit::OutputTooLarge,
        Exit::ArchiveTooLarge,
        Exit::MemoryLimit,
        Exit::Crash,
    ];

    /// The exit code of the process.
    pub fn code(self) -> i32 {
        self as i32
    }

    /// The value of an exit code, or `None` for a code that `strata-extract` does not give.
    pub fn from_code(code: i32) -> Option<Exit> {
        Self::ALL.into_iter().find(|e| e.code() == code)
    }
}

/// The kind of a file from its first bytes only (design 0102). The worker and this process use
/// it, so both agree on a PDF, and the worker opens no archive. The file name and the content
/// type are not trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Magic {
    Pdf,
    Zip,
    Cfb,
    Other,
}

impl Magic {
    pub fn of(bytes: &[u8]) -> Self {
        if bytes.starts_with(b"%PDF-") {
            Magic::Pdf
        } else if bytes.starts_with(b"PK\x03\x04") {
            Magic::Zip
        } else if bytes.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
            Magic::Cfb
        } else {
            Magic::Other
        }
    }

    /// The label of the format in the metrics and the traces of the worker (0133).
    pub fn as_str(self) -> &'static str {
        match self {
            Magic::Pdf => "pdf",
            Magic::Zip => "zip",
            Magic::Cfb => "cfb",
            Magic::Other => "other",
        }
    }
}

/// The text of each location of a file, with the count of its bytes. A reader stops at the
/// output limit with `OutputTooLarge`, because no pipe limits a reader in this process.
pub(crate) struct Texts {
    parts: Vec<String>,
    len: u64,
}

impl Texts {
    /// One location, for a file of sections.
    pub(crate) fn new() -> Self {
        Texts {
            parts: vec![String::new()],
            len: 0,
        }
    }

    /// No location, for a file of slides or worksheets.
    pub(crate) fn empty() -> Self {
        Texts {
            parts: Vec::new(),
            len: 0,
        }
    }

    /// Starts the next location.
    pub(crate) fn next(&mut self) {
        self.parts.push(String::new());
    }

    pub(crate) fn count(&self) -> usize {
        self.parts.len()
    }

    /// True when the last location has text that is not whitespace.
    pub(crate) fn has_text(&self) -> bool {
        self.parts.last().is_some_and(|p| !p.trim().is_empty())
    }

    /// Adds `s` to the location `i`.
    pub(crate) fn push_at(&mut self, i: usize, s: &str) -> Result<(), Exit> {
        self.len += s.len() as u64;
        if self.len > MAX_OUTPUT {
            return Err(Exit::OutputTooLarge);
        }
        if let Some(part) = self.parts.get_mut(i) {
            part.push_str(s);
        }
        Ok(())
    }

    /// Adds `s` to the last location.
    pub(crate) fn push(&mut self, s: &str) -> Result<(), Exit> {
        if self.parts.is_empty() {
            self.next();
        }
        self.push_at(self.parts.len() - 1, s)
    }

    /// The end of a table cell: the end of its last paragraph gives no newline, so one row of a
    /// table is one line.
    pub(crate) fn end_cell(&mut self) -> Result<(), Exit> {
        if let Some(part) = self.parts.last_mut()
            && part.ends_with('\n')
        {
            part.pop();
            self.len -= 1;
        }
        self.push("\t")
    }

    pub(crate) fn into_parts(self) -> Vec<String> {
        self.parts
    }
}

/// The text of one page, the same for each parser (0161): a soft hyphen at the end of a line goes
/// with its line break, so the two parts of the word join. Each other soft hyphen and each bidi
/// control goes. Each other control character but newline and tab becomes a space, so two words
/// stay apart. NUL is one of them: PostgreSQL cannot store it in a `text` value.
pub fn clean(page: &str) -> String {
    let joined = page
        .replace("\u{ad}\r\n", "")
        .replace("\u{ad}\n", "")
        .replace("\u{ad}\r", "");
    joined
        .chars()
        .filter_map(|c| match c {
            '\u{ad}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => None,
            '\n' | '\t' => Some(c),
            // `is_control` is the category Cc: U+0000 to U+001F and U+007F to U+009F.
            c if c.is_control() => Some(' '),
            c => Some(c),
        })
        .collect()
}

/// The JSON document of 0049 and design 0102: the format, the count of locations, and one block
/// of `kind` for each location with text, after `clean`.
fn document<S: AsRef<str>>(format: &str, kind: &str, parts: &[S]) -> serde_json::Value {
    let blocks: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, part)| (i, clean(part.as_ref())))
        .filter(|(_, part)| !part.trim().is_empty())
        .map(|(i, part)| serde_json::json!({"kind": kind, "index": i + 1, "text": part.trim()}))
        .collect();
    serde_json::json!({"format": format, "count": parts.len(), "blocks": blocks})
}

/// The JSON document for the text of a PDF parser. Each parser ends each page with a form feed.
/// A page with no text gets no block, so a PDF with no text gives an empty list.
pub fn pdf_document(text: &str) -> serde_json::Value {
    let pages = text.matches('\u{c}').count();
    let parts: Vec<&str> = text.split('\u{c}').take(pages).collect();
    document("pdf", "page", &parts)
}

/// The document of a DOCX, PPTX or XLSX archive, or of text with the CSV hint (design 0102).
fn other_document(magic: Magic, bytes: &[u8], csv: bool) -> Result<serde_json::Value, Exit> {
    use archive::{Archive, Office};
    match magic {
        Magic::Zip => {
            let mut archive = Archive::open(bytes)?;
            let office = archive.office().ok_or(Exit::UnsupportedFormat)?;
            archive.check_declared()?;
            Ok(match office {
                Office::Docx => {
                    document("docx", "section", &docx::read(&mut archive)?.into_parts())
                }
                Office::Pptx => document("pptx", "slide", &pptx::read(&mut archive)?.into_parts()),
                Office::Xlsx => document("xlsx", "sheet", &xlsx::read(bytes)?.into_parts()),
            })
        }
        // An Office file with a password is a CFB container with this stream (0007).
        Magic::Cfb => match cfb::CompoundFile::open(std::io::Cursor::new(bytes)) {
            Ok(c) if c.is_stream("/EncryptedPackage") => Err(Exit::EncryptedFile),
            _ => Err(Exit::UnsupportedFormat),
        },
        Magic::Other => match delimited::text(bytes) {
            Some(text) if csv => Ok(document(
                "csv",
                "section",
                &delimited::csv(text)?.into_parts(),
            )),
            _ => Err(Exit::UnsupportedFormat),
        },
        Magic::Pdf => Err(Exit::Crash),
    }
}

/// The exit code for a `mutool` that did not end with 0. Its exit code 1 means "cannot open the
/// file" for a user password and for a broken file alike, so the bytes decide.
// shortcut: a broken file with the bytes `/Encrypt` gets EncryptedFile, not MalformedFile. Both
// fail the revision with no retry; read the message of mutool if the class must be exact.
pub fn mutool_failure(status: ExitStatus, bytes: &[u8]) -> Exit {
    match status.code() {
        Some(1) if bytes.windows(8).any(|w| w == b"/Encrypt") => Exit::EncryptedFile,
        Some(1) => Exit::MalformedFile,
        // A stop on a signal has no code. The process is PID 1, so it reports the crash itself.
        _ => Exit::Crash,
    }
}

/// The exit code for the class of PDFBox that did not end with 0: 11 for a password, 12 for each
/// other error of PDFBox, 13 for a full heap (`java/PdfboxText.java`).
pub fn pdfbox_failure(status: ExitStatus) -> Exit {
    match status.code() {
        Some(11) => Exit::EncryptedFile,
        Some(12) => Exit::MalformedFile,
        Some(13) => Exit::MemoryLimit,
        _ => Exit::Crash,
    }
}

/// Starts `cmd`, writes `stdin` to it, closes the pipe, and reads at most `MAX_OUTPUT` and one
/// byte of its output. The error is the exit code of this process.
fn child_output(mut cmd: Command, stdin: &[u8]) -> Result<(ExitStatus, Vec<u8>), Exit> {
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // The sandbox has no /dev/null, and its standard error goes nowhere.
        .stderr(Stdio::inherit())
        .spawn()
    else {
        return Err(Exit::Crash);
    };
    // A parser that stops early closes the pipe: the error of the write is not the result.
    let _ = child.stdin.take().map(|mut s| s.write_all(stdin));
    let mut text = Vec::new();
    let read = child
        .stdout
        .take()
        .map(|out| out.take(MAX_OUTPUT + 1).read_to_end(&mut text));
    if text.len() as u64 > MAX_OUTPUT {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Exit::OutputTooLarge);
    }
    let status = child.wait().map_err(|_| Exit::Crash)?;
    if status.success() && !matches!(read, Some(Ok(_))) {
        return Err(Exit::Crash);
    }
    Ok((status, text))
}

/// The text of `accurate`: `mutool draw -q -F text -o - <input>`. Each page ends with a form feed.
fn accurate(paths: &Paths, bytes: &[u8]) -> Result<String, Exit> {
    let mut cmd = Command::new(&paths.mutool);
    cmd.args(["draw", "-q", "-F", "text", "-o", "-", &paths.input]);
    match child_output(cmd, &[])? {
        (s, text) if s.success() => Ok(String::from_utf8_lossy(&text).into_owned()),
        (s, _) => Err(mutool_failure(s, bytes)),
    }
}

/// The text of `robust`: the class of Strata on the JRE, with the bytes on standard input.
fn robust(paths: &Paths, bytes: &[u8]) -> Result<String, Exit> {
    let mut cmd = Command::new(format!("{}/bin/java", paths.jre));
    let classpath = format!("{0}/classes:{0}/pdfbox-app.jar", paths.pdfbox);
    cmd.args(JVM_FLAGS).args(["-cp", &classpath, "PdfboxText"]);
    match child_output(cmd, bytes)? {
        (s, text) if s.success() => Ok(String::from_utf8_lossy(&text).into_owned()),
        (s, _) => Err(pdfbox_failure(s)),
    }
}

/// The text of `fast`: PDFium in this process, with a form feed after each page.
fn fast(paths: &Paths, bytes: &[u8]) -> Result<String, Exit> {
    use pdfium_render::prelude::{Pdfium, PdfiumError, PdfiumInternalError};
    // PDFium binds one time in a process. The process extracts one file; the L0 tests extract
    // many in one process, all with the same folder.
    static PDFIUM: std::sync::OnceLock<Option<Pdfium>> = std::sync::OnceLock::new();
    let lib = Pdfium::pdfium_platform_library_name_at_path(&paths.pdfium);
    let pdfium = PDFIUM
        .get_or_init(|| Pdfium::bind_to_library(lib).ok().map(Pdfium::new))
        .as_ref()
        .ok_or(Exit::Crash)?;
    let doc = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|e| match e {
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                Exit::EncryptedFile
            }
            PdfiumError::PdfiumLibraryInternalError(
                PdfiumInternalError::FormatError | PdfiumInternalError::FileError,
            ) => Exit::MalformedFile,
            _ => Exit::Crash,
        })?;
    let mut text = String::new();
    for page in doc.pages().iter() {
        // PDFium joins a word at a soft hyphen at the end of a line, and gives U+0002 (U+FFFE in
        // some calls) in place of the hyphen and the line break. They go back, so `clean` joins
        // the word as it does for the other parsers.
        let page = page.text().map_err(|_| Exit::Crash)?.all();
        text.push_str(&page.replace(['\u{2}', '\u{fffe}'], "\u{ad}\n"));
        text.push('\u{c}');
        if text.len() as u64 > MAX_OUTPUT {
            return Err(Exit::OutputTooLarge);
        }
    }
    Ok(text)
}

/// Reads the file from `input`, writes the JSON document to `output`, and gives the exit code.
/// `args` are the arguments of the process: the value of `pdf_parser`, and the optional CSV hint
/// `csv`. A missing value, a value that is not one of the three, a second argument that is not
/// `csv`, and a third argument are a crash.
pub fn run(args: &[&str], paths: &Paths, input: impl Read, mut output: impl Write) -> Exit {
    let Some(parser) = args.first().and_then(|a| PdfParser::parse(a)) else {
        return Exit::Crash;
    };
    let csv = match args[1..] {
        [] => false,
        ["csv"] => true,
        _ => return Exit::Crash,
    };
    let mut bytes = Vec::new();
    if input.take(MAX_INPUT + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_INPUT
    {
        return Exit::Crash;
    }
    let document = match Magic::of(&bytes) {
        Magic::Pdf => {
            let text = match parser {
                PdfParser::Accurate => accurate(paths, &bytes),
                PdfParser::Fast => fast(paths, &bytes),
                PdfParser::Robust => robust(paths, &bytes),
            };
            match text {
                Ok(t) => pdf_document(&t),
                Err(code) => return code,
            }
        }
        magic => match other_document(magic, &bytes, csv) {
            Ok(d) => d,
            Err(code) => return code,
        },
    };
    if serde_json::to_writer(&mut output, &document).is_err() || output.flush().is_err() {
        return Exit::Crash;
    }
    Exit::Ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn the_kind_comes_from_the_first_bytes() {
        assert_eq!(Magic::of(b"%PDF-1.7\n"), Magic::Pdf);
        assert_eq!(Magic::of(b"PK\x03\x04"), Magic::Zip);
        assert_eq!(Magic::of(&fixtures::encrypted()), Magic::Cfb);
        assert_eq!(Magic::of(b" %PDF-1.7"), Magic::Other);
        assert_eq!(Magic::of(b""), Magic::Other);
        assert_eq!(
            [Magic::Pdf, Magic::Zip, Magic::Cfb, Magic::Other].map(Magic::as_str),
            ["pdf", "zip", "cfb", "other"]
        );
    }

    #[test]
    fn one_block_for_each_page_with_text() {
        let document = pdf_document("alpha\n\n\u{c}\n\u{c}bravo\n\u{c}");
        assert_eq!(
            document,
            serde_json::json!({"format": "pdf", "count": 3, "blocks": [
                {"kind": "page", "index": 1, "text": "alpha"},
                {"kind": "page", "index": 3, "text": "bravo"},
            ]})
        );
    }

    #[test]
    fn a_nul_becomes_a_space() {
        let document = pdf_document("a\0b\u{c}\0\u{c}");
        assert_eq!(
            document["blocks"],
            serde_json::json!([{"kind": "page", "index": 1, "text": "a b"}])
        );
    }

    #[test]
    fn a_soft_hyphen_at_the_end_of_a_line_joins_the_word() {
        assert_eq!(clean("exam\u{ad}\nple text"), "example text");
        assert_eq!(clean("exam\u{ad}\r\nple"), "example");
    }

    #[test]
    fn each_other_soft_hyphen_and_each_bidi_control_goes() {
        assert_eq!(
            clean("co\u{ad}op \u{200f}abc\u{2066}def\u{2069}"),
            "coop abcdef"
        );
        let bidi = "\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}";
        assert_eq!(clean(&format!("a{bidi}b")), "ab");
    }

    #[test]
    fn a_control_character_becomes_a_space() {
        assert_eq!(
            clean("one\u{0}two\rthree\u{1b}four\u{85}five\nsix\tseven\u{7f}end"),
            "one two three four five\nsix\tseven end"
        );
        for c in (0u32..0x20).chain(0x7f..0xa0) {
            let c = char::from_u32(c).unwrap();
            let want = if c == '\n' || c == '\t' { c } else { ' ' };
            assert_eq!(clean(&c.to_string()), want.to_string(), "{:?}", c);
        }
    }

    #[test]
    fn text_with_none_of_them_stays_equal() {
        let text = "Latin text, 42 digits!\nعربي نص\tעברית (quote) \u{a0}café\u{2010}naïve";
        assert_eq!(clean(text), text);
    }

    #[test]
    fn a_pdf_with_no_text_gives_no_blocks() {
        assert_eq!(
            pdf_document("\n\u{c}"),
            serde_json::json!({"format": "pdf", "count": 1, "blocks": []})
        );
    }

    /// Paths where no parser exists.
    fn nowhere() -> Paths {
        Paths {
            mutool: "/nonexistent/mutool".into(),
            input: "/nonexistent/in.pdf".into(),
            pdfium: "/nonexistent".into(),
            jre: "/nonexistent".into(),
            pdfbox: "/nonexistent".into(),
        }
    }

    /// The exit code and the JSON document of `run` with `args`, with no PDF parser.
    fn extract(args: &[&str], bytes: &[u8]) -> (Exit, Option<serde_json::Value>) {
        let mut out = Vec::new();
        let code = run(args, &nowhere(), bytes, &mut out);
        (code, serde_json::from_slice(&out).ok())
    }

    #[test]
    fn a_format_that_is_not_pdf_starts_no_parser() {
        let docx = fixtures::docx(&fixtures::p("alpha"));
        for p in PdfParser::ALL {
            let (code, doc) = extract(&[p.as_str()], &docx);
            assert_eq!(code, Exit::Ok, "{p:?}");
            assert_eq!(doc.unwrap()["format"], "docx");
        }
    }

    #[test]
    fn tc_7_07_a_zip_archive_and_a_container_that_are_not_office_files() {
        // TC-7-07: the bytes of a ZIP archive, whatever the name. TC-102-09: no main part.
        for bytes in [
            fixtures::zip(&[("report.pdf", "%PDF-1.7")]),
            fixtures::cfb(&["WordDocument"]),
        ] {
            assert_eq!(
                extract(&["accurate"], &bytes),
                (Exit::UnsupportedFormat, None)
            );
        }
        assert_eq!(
            extract(&["accurate"], b"PK\x03\x04 report.pdf").0,
            Exit::MalformedFile
        );
    }

    #[test]
    fn a_dtd_in_a_docx_or_a_pptx_part_is_malformed() {
        let dtd = r#"<!DOCTYPE a [<!ENTITY a "b"><!ENTITY c "&a;&a;">]>"#;
        let document = format!(
            r#"{dtd}<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}</w:body></w:document>"#,
            fixtures::p("alpha")
        );
        let docx = fixtures::docx_with("", &[("word/document.xml", &document)]);
        let slide = format!(
            r#"{dtd}<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:p><a:r><a:t>bravo</a:t></a:r></a:p></p:sld>"#
        );
        let pptx = fixtures::pptx_with_part(&[("bravo", None)], "ppt/slides/slide1.xml", &slide);
        for bytes in [docx, pptx] {
            assert_eq!(extract(&["accurate"], &bytes), (Exit::MalformedFile, None));
        }
    }

    #[test]
    fn tc_102_07_an_office_file_with_a_password() {
        assert_eq!(
            extract(&["accurate"], &fixtures::encrypted()),
            (Exit::EncryptedFile, None)
        );
    }

    #[test]
    fn tc_7_09_the_known_text_of_each_format() {
        let cases = [
            (
                fixtures::docx(&fixtures::p("alpha")),
                "docx",
                "section",
                "alpha",
            ),
            (fixtures::pptx(&[("bravo", None)]), "pptx", "slide", "bravo"),
            (
                fixtures::xlsx(&[&[&["charlie"]]]),
                "xlsx",
                "sheet",
                "charlie",
            ),
            (b"delta,echo\n".to_vec(), "csv", "section", "delta\techo"),
        ];
        for (bytes, format, kind, text) in cases {
            let (code, doc) = extract(&["accurate", "csv"], &bytes);
            assert_eq!(code, Exit::Ok, "{format}");
            assert_eq!(
                doc.unwrap(),
                serde_json::json!({"format": format, "count": 1, "blocks": [
                    {"kind": kind, "index": 1, "text": text}]})
            );
        }
    }

    #[test]
    fn tc_102_05_text_needs_the_hint() {
        assert_eq!(
            extract(&["accurate"], b"a,b\n"),
            (Exit::UnsupportedFormat, None)
        );
        assert_eq!(
            extract(&["accurate", "csv"], b"caf\xE9,b"),
            (Exit::UnsupportedFormat, None)
        );
        let (code, doc) = extract(&["accurate", "csv"], b"\xEF\xBB\xBFa,b");
        assert_eq!(code, Exit::Ok);
        assert_eq!(doc.unwrap()["blocks"][0]["text"], "a\tb");
    }

    #[test]
    fn tc_102_06_an_xlsx_file_with_the_hint_is_xlsx() {
        let (code, doc) = extract(&["accurate", "csv"], &fixtures::xlsx(&[&[&["a"]]]));
        assert_eq!(code, Exit::Ok);
        assert_eq!(doc.unwrap()["format"], "xlsx");
    }

    #[test]
    fn a_declared_size_above_the_limit() {
        let bytes =
            fixtures::with_declared_size(&fixtures::docx(&fixtures::p("a")), None, 0xFFFF_FFF0);
        assert_eq!(
            extract(&["accurate"], &bytes),
            (Exit::ArchiveTooLarge, None)
        );
    }

    #[test]
    fn a_reader_stops_at_the_output_limit() {
        let word = "word ".repeat(1024 * 1024);
        let big = |n: usize| fixtures::docx(&fixtures::p(&word).repeat(n));
        assert_eq!(extract(&["accurate"], &big(10)).0, Exit::OutputTooLarge);
        assert_eq!(extract(&["accurate"], &big(9)).0, Exit::Ok);
    }

    #[test]
    fn a_parser_that_does_not_start_is_a_crash() {
        for p in PdfParser::ALL {
            let code = run(&[p.as_str()], &nowhere(), &b"%PDF-1.7"[..], Vec::new());
            assert_eq!(code, Exit::Crash, "{p:?}");
        }
    }

    #[test]
    fn no_argument_or_a_value_that_is_not_one_of_the_three_is_a_crash() {
        let bad: [&[&str]; 7] = [
            &[],
            &[""],
            &["mupdf"],
            &["Accurate"],
            &["accurate", "CSV"],
            &["accurate", ""],
            &["accurate", "csv", "csv"],
        ];
        for arg in bad {
            let mut out = Vec::new();
            assert_eq!(
                run(arg, &nowhere(), &b"%PDF-1.7"[..], &mut out),
                Exit::Crash,
                "{arg:?}"
            );
            assert!(out.is_empty());
        }
    }

    #[test]
    fn an_input_above_the_limit_is_a_crash() {
        let input = io::repeat(b'%').take(MAX_INPUT + 1);
        assert_eq!(
            run(&["accurate"], &nowhere(), input, Vec::new()),
            Exit::Crash
        );
    }

    #[test]
    fn each_value_reads_back() {
        for p in PdfParser::ALL {
            assert_eq!(PdfParser::parse(p.as_str()), Some(p));
        }
        assert_eq!(PdfParser::parse("mupdf"), None);
    }

    #[test]
    fn a_full_heap_of_the_jvm_is_the_memory_limit() {
        use std::os::unix::process::ExitStatusExt;
        let exit = |code: i32| pdfbox_failure(ExitStatus::from_raw(code << 8));
        assert_eq!(exit(11), Exit::EncryptedFile);
        assert_eq!(exit(12), Exit::MalformedFile);
        assert_eq!(exit(13), Exit::MemoryLimit);
        assert_eq!(exit(1), Exit::Crash);
        assert_eq!(Exit::MemoryLimit.code(), 15);
    }

    #[test]
    fn each_exit_code_is_below_128_and_reads_back() {
        for e in Exit::ALL {
            assert!((0..128).contains(&e.code()));
            assert_eq!(Exit::from_code(e.code()), Some(e));
        }
        assert_eq!(Exit::from_code(1), None);
    }
}
