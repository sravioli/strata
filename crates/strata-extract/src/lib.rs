//! The extraction process of tech design 0007: the file on standard input, one JSON document of
//! tech design 0049 on standard output, or a class as a fixed exit code.
//!
//! The one argument is the value `pdf_parser` of the revision (tech design 0161). It selects the
//! parser of a PDF: `mutool` for `accurate`, PDFium in this process for `fast`, and PDFBox on the
//! JRE for `robust`. The process runs in nsjail as PID 1, with `pids.max` 2 (16 for `robust`).
//! Thus it uses one thread: it writes the bytes to the parser, closes the pipe, and then reads the
//! output (each parser reads all of its input before it writes). The worker (crate `strata`) maps
//! the exit codes to the classes of 0007.

use std::io::{Read, Write};
use std::process::{Command, ExitStatus, Stdio};

/// The maximum size of a file (ADR 0005). The worker sends at most this many bytes.
pub const MAX_INPUT: u64 = 100 * 1024 * 1024;
/// The output limit of 0007. The worker also stops the process at this limit.
pub const MAX_OUTPUT: u64 = 50 * 1024 * 1024;
/// `mutool` of the system (`mupdf-tools`), in the read-only file system of the sandbox. The image
/// of the worker pins it (#43).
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
    /// The parser stopped on a signal or did not start, or the input was above the limit.
    Crash = 20,
}

impl Exit {
    pub const ALL: [Exit; 6] = [
        Exit::Ok,
        Exit::UnsupportedFormat,
        Exit::EncryptedFile,
        Exit::MalformedFile,
        Exit::OutputTooLarge,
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

/// The format, from the first bytes only. The file name and the content type are not trusted.
#[derive(Debug, PartialEq, Eq)]
pub enum Format {
    Pdf,
    Unsupported,
}

pub fn detect(bytes: &[u8]) -> Format {
    if bytes.starts_with(b"%PDF-") {
        Format::Pdf
    } else {
        Format::Unsupported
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

/// The JSON document of 0049 for the text of a parser. Each parser ends each page with a form
/// feed. A page with no text gets no block, so a PDF with no text gives an empty list.
pub fn pdf_document(text: &str) -> serde_json::Value {
    let pages = text.matches('\u{c}').count();
    let blocks: Vec<_> = text
        .split('\u{c}')
        .take(pages)
        .enumerate()
        .map(|(i, page)| (i, clean(page)))
        .filter(|(_, page)| !page.trim().is_empty())
        .map(|(i, page)| serde_json::json!({"kind": "page", "index": i + 1, "text": page.trim()}))
        .collect();
    serde_json::json!({"format": "pdf", "pages": pages, "blocks": blocks})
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
/// other error of PDFBox (`java/PdfboxText.java`).
pub fn pdfbox_failure(status: ExitStatus) -> Exit {
    match status.code() {
        Some(11) => Exit::EncryptedFile,
        Some(12) => Exit::MalformedFile,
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
/// `parser` is the argument of the process: a missing value, or a value that is not one of the
/// three, is a crash.
pub fn run(parser: Option<&str>, paths: &Paths, input: impl Read, mut output: impl Write) -> Exit {
    let Some(parser) = parser.and_then(PdfParser::parse) else {
        return Exit::Crash;
    };
    let mut bytes = Vec::new();
    if input.take(MAX_INPUT + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 > MAX_INPUT
    {
        return Exit::Crash;
    }
    if detect(&bytes) == Format::Unsupported {
        return Exit::UnsupportedFormat;
    }
    let text = match parser {
        PdfParser::Accurate => accurate(paths, &bytes),
        PdfParser::Fast => fast(paths, &bytes),
        PdfParser::Robust => robust(paths, &bytes),
    };
    let text = match text {
        Ok(t) => t,
        Err(code) => return code,
    };
    let document = pdf_document(&text);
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
    fn the_format_comes_from_the_first_bytes() {
        assert_eq!(detect(b"%PDF-1.7\n"), Format::Pdf);
        assert_eq!(detect(b"PK\x03\x04"), Format::Unsupported);
        assert_eq!(detect(b" %PDF-1.7"), Format::Unsupported);
        assert_eq!(detect(b""), Format::Unsupported);
    }

    #[test]
    fn one_block_for_each_page_with_text() {
        let document = pdf_document("alpha\n\n\u{c}\n\u{c}bravo\n\u{c}");
        assert_eq!(
            document,
            serde_json::json!({"format": "pdf", "pages": 3, "blocks": [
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
            serde_json::json!({"format": "pdf", "pages": 1, "blocks": []})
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

    #[test]
    fn a_format_that_is_not_pdf_starts_no_parser() {
        for p in PdfParser::ALL {
            let mut out = Vec::new();
            let code = run(
                Some(p.as_str()),
                &nowhere(),
                &b"PK\x03\x04 report.pdf"[..],
                &mut out,
            );
            assert_eq!(code, Exit::UnsupportedFormat, "{p:?}");
            assert!(out.is_empty());
        }
    }

    #[test]
    fn a_parser_that_does_not_start_is_a_crash() {
        for p in PdfParser::ALL {
            let code = run(Some(p.as_str()), &nowhere(), &b"%PDF-1.7"[..], Vec::new());
            assert_eq!(code, Exit::Crash, "{p:?}");
        }
    }

    #[test]
    fn no_argument_or_a_value_that_is_not_one_of_the_three_is_a_crash() {
        for arg in [None, Some(""), Some("mupdf"), Some("Accurate")] {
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
            run(Some("accurate"), &nowhere(), input, Vec::new()),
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
    fn each_exit_code_is_below_128_and_reads_back() {
        for e in Exit::ALL {
            assert!((0..128).contains(&e.code()));
            assert_eq!(Exit::from_code(e.code()), Some(e));
        }
        assert_eq!(Exit::from_code(1), None);
    }
}
