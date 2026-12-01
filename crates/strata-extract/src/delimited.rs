//! Text and CSV (design 0102). Bytes are text when they are valid UTF-8 with no NUL. The CSV hint
//! selects the CSV reader for text only.

use crate::{Exit, Texts};

/// The text of `bytes` with no UTF-8 byte order mark, or `None` when the bytes are not text.
pub fn text(bytes: &[u8]) -> Option<&str> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// The CSV hint (design 0102): the media type `text/csv` with no parameters, or a file name that
/// ends with `.csv`, in any case. Both come from the client and are not trusted.
pub fn csv_hint(content_type: &str, file_name: &str) -> bool {
    let media = content_type.split(';').next().unwrap_or_default().trim();
    media.eq_ignore_ascii_case("text/csv")
        || file_name
            .len()
            .checked_sub(4)
            .and_then(|i| file_name.get(i..))
            .is_some_and(|ext| ext.eq_ignore_ascii_case(".csv"))
}

/// One location `section` 1: one line for each record, and a tab between fields. The comma is
/// the separator. Records can have different counts of fields.
pub fn csv(text: &str) -> Result<Texts, Exit> {
    let mut texts = Texts::new();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    for record in reader.records() {
        let record = record.map_err(|_| Exit::MalformedFile)?;
        let line: Vec<&str> = record.iter().collect();
        texts.push(&line.join("\t"))?;
        texts.push("\n")?;
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tc_102_04_a_field_in_quotes() {
        let t = csv("name,note\nx,\"a, b\nc \"\"q\"\"\"\ny\n").unwrap();
        assert_eq!(t.into_parts(), ["name\tnote\nx\ta, b\nc \"q\"\ny\n"]);
    }

    #[test]
    fn a_csv_file_with_semicolons() {
        let t = csv("alpha;bravo\ncharlie;delta\n").unwrap();
        assert_eq!(t.into_parts(), ["alpha;bravo\ncharlie;delta\n"]);
    }

    #[test]
    fn bytes_that_are_text() {
        assert_eq!(text(b"\xEF\xBB\xBFa,b"), Some("a,b"));
        assert_eq!(text(b"caf\xE9"), None);
        assert_eq!(text(b"a\0b"), None);
        assert_eq!(text(b""), Some(""));
    }

    #[test]
    fn the_csv_hint() {
        for (ct, name, want) in [
            ("text/csv", "", true),
            ("Text/CSV; charset=utf-8", "export", true),
            ("application/octet-stream", "data.CSV", true),
            ("text/plain", "data.txt", false),
            ("text/csvx", "csv", false),
            ("", "", false),
            ("", "é.csv", true),
            ("", "é", false),
        ] {
            assert_eq!(csv_hint(ct, name), want, "{ct} {name}");
        }
    }
}
