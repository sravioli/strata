//! Test files of design 0102, built in memory: DOCX, PPTX, XLSX, a plain ZIP archive and CFB
//! containers. The L0 tests of this crate and the L1 and L2 tests of `strata-tests` use them, so
//! the repository holds no binary fixture of these formats. The text that a test gives must not
//! need escaping in XML.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// A ZIP archive with `entries`, compressed with deflate.
pub fn zip(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, SimpleFileOptions::default()).unwrap();
        w.write_all(data.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// A ZIP archive with `entries`, each with the flag of an encrypted entry (bit 0 of the general
/// purpose flags) in its local header and in the central directory.
pub fn zip_with_password(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut out = zip(entries);
    let mut i = 0;
    while i + 4 <= out.len() {
        let at = match &out[i..i + 4] {
            b"PK\x01\x02" => Some(i + 8),
            b"PK\x03\x04" => Some(i + 6),
            _ => None,
        };
        if let Some(at) = at {
            out[at] |= 1;
        }
        i += 1;
    }
    out
}

/// The archive `bytes` with the uncompressed size of the entry `name` set to `size`, in the
/// central directory and in its local header. `None` sets each entry. The test archives hold no
/// such signature in their data.
pub fn with_declared_size(bytes: &[u8], name: Option<&str>, size: u32) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let field = |b: &[u8], at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let mut i = 0;
    while i + 46 <= out.len() {
        // The offset of the size, and of the length and the start of the name.
        let at = match &out[i..i + 4] {
            b"PK\x01\x02" => Some((i + 24, field(&out, i + 28), i + 46)),
            b"PK\x03\x04" => Some((i + 22, field(&out, i + 26), i + 30)),
            _ => None,
        };
        if let Some((size_at, len, name_at)) = at {
            let this = out.get(name_at..name_at + len);
            if name.is_none_or(|n| this == Some(n.as_bytes())) {
                out[size_at..size_at + 4].copy_from_slice(&size.to_le_bytes());
            }
        }
        i += 1;
    }
    out
}

/// The archive with `defaults`, where an entry of `extra` with the same name replaces a default.
fn office(defaults: Vec<(&str, String)>, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut entries: Vec<(&str, &str)> = defaults
        .iter()
        .filter(|(n, _)| !extra.iter().any(|(e, _)| e == n))
        .map(|(n, d)| (*n, d.as_str()))
        .collect();
    entries.extend_from_slice(extra);
    zip(&entries)
}

const TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>"#;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// A paragraph with `text`.
pub fn p(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// A paragraph of the style `Heading1`, which has the outline level 0.
pub fn h1(text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// A DOCX file whose body is `body`.
pub fn docx(body: &str) -> Vec<u8> {
    docx_with(body, &[])
}

/// A DOCX file whose body is `body`, with the parts of `extra`.
pub fn docx_with(body: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let document = format!(r#"<w:document xmlns:w="{W}"><w:body>{body}</w:body></w:document>"#);
    let styles = format!(
        r#"<w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:styleId="Normal"/><w:style w:type="paragraph" w:styleId="Heading1"><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style></w:styles>"#
    );
    office(
        vec![
            ("[Content_Types].xml", TYPES.into()),
            ("word/document.xml", document),
            ("word/styles.xml", styles),
        ],
        extra,
    )
}

/// A DOCX file whose `word/document.xml` holds `bytes` bytes of small XML comments and no text.
pub fn docx_comments(bytes: usize) -> Vec<u8> {
    let head = format!(r#"<w:document xmlns:w="{W}"><w:body>"#);
    let tail = "</w:body></w:document>";
    let mut document = String::with_capacity(bytes + head.len() + tail.len());
    document.push_str(&head);
    while document.len() < bytes {
        document.push_str("<!--x-->");
    }
    document.push_str(tail);
    docx_with("", &[("word/document.xml", &document)])
}

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

fn sld(root: &str, text: &str, attrs: &str) -> String {
    let body = if text.is_empty() {
        String::new()
    } else {
        format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>")
    };
    format!(
        r#"<p:{root} xmlns:p="{P}" xmlns:a="{A}"{attrs}><p:cSld><p:spTree><p:sp><p:txBody>{body}</p:txBody></p:sp></p:spTree></p:cSld></p:{root}>"#
    )
}

/// A PPTX file with one slide for each item: its text, and the text of its notes. The list of
/// slides gives the slides in the order of `order`, and `hidden` hides each slide.
fn pptx_parts(
    slides: &[(&str, Option<&str>)],
    order: &[usize],
    hidden: bool,
) -> Vec<(String, String)> {
    let mut parts = vec![("[Content_Types].xml".to_string(), TYPES.to_string())];
    let ids: String = order
        .iter()
        .map(|i| format!(r#"<p:sldId id="{}" r:id="rId{i}"/>"#, 255 + i))
        .collect();
    parts.push((
        "ppt/presentation.xml".into(),
        format!(r#"<p:presentation xmlns:p="{P}" xmlns:r="{R}"><p:sldIdLst>{ids}</p:sldIdLst></p:presentation>"#),
    ));
    let rels: String = (1..=slides.len())
        .map(|i| {
            format!(r#"<Relationship Id="rId{i}" Type="{R}/slide" Target="slides/slide{i}.xml"/>"#)
        })
        .collect();
    parts.push((
        "ppt/_rels/presentation.xml.rels".into(),
        format!(r#"<Relationships xmlns="{REL}">{rels}</Relationships>"#),
    ));
    let attrs = if hidden { r#" show="0""# } else { "" };
    for (i, (text, notes)) in slides.iter().enumerate() {
        let n = i + 1;
        parts.push((format!("ppt/slides/slide{n}.xml"), sld("sld", text, attrs)));
        if let Some(notes) = notes {
            parts.push((
                format!("ppt/slides/_rels/slide{n}.xml.rels"),
                format!(r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/notesSlide" Target="../notesSlides/notesSlide{n}.xml"/></Relationships>"#),
            ));
            parts.push((
                format!("ppt/notesSlides/notesSlide{n}.xml"),
                sld("notes", notes, ""),
            ));
        }
    }
    parts
}

fn zip_owned(parts: &[(String, String)]) -> Vec<u8> {
    let entries: Vec<(&str, &str)> = parts
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_str()))
        .collect();
    zip(&entries)
}

/// A PPTX file with one slide for each item: its text, and the text of its notes.
pub fn pptx(slides: &[(&str, Option<&str>)]) -> Vec<u8> {
    let order: Vec<usize> = (1..=slides.len()).collect();
    zip_owned(&pptx_parts(slides, &order, false))
}

/// A PPTX file whose list of slides gives the slides in the order of the numbers.
pub fn pptx_ordered(slides: &[(&str, usize)], hidden: bool) -> Vec<u8> {
    let texts: Vec<(&str, Option<&str>)> = slides.iter().map(|(t, _)| (*t, None)).collect();
    let order: Vec<usize> = slides.iter().map(|(_, o)| *o).collect();
    let mut by_order: Vec<usize> = (1..=slides.len()).collect();
    by_order.sort_by_key(|i| order[i - 1]);
    zip_owned(&pptx_parts(&texts, &by_order, hidden))
}

/// A PPTX file whose part `name` holds `xml`.
pub fn pptx_with_part(slides: &[(&str, Option<&str>)], name: &str, xml: &str) -> Vec<u8> {
    let order: Vec<usize> = (1..=slides.len()).collect();
    let mut parts = pptx_parts(slides, &order, false);
    parts.retain(|(n, _)| n != name);
    parts.push((name.into(), xml.into()));
    zip_owned(&parts)
}

/// A PPTX file with no part `missing`.
pub fn pptx_without(slides: &[(&str, Option<&str>)], missing: &str) -> Vec<u8> {
    let order: Vec<usize> = (1..=slides.len()).collect();
    let mut parts = pptx_parts(slides, &order, false);
    parts.retain(|(n, _)| n != missing);
    zip_owned(&parts)
}

const S: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";

/// The name of the column `i`, from 0: `A` to `Z`, then `AA`.
fn column(mut i: usize) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + u8::try_from(i % 26).unwrap());
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap()
}

/// The XML of a worksheet. A number is a number cell, an empty text is no cell, and each other
/// text is an inline string.
fn sheet(rows: &[&[&str]]) -> String {
    let mut data = String::new();
    for (r, row) in rows.iter().enumerate() {
        data.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (c, v) in row.iter().enumerate() {
            let at = format!("{}{}", column(c), r + 1);
            if v.is_empty() {
                continue;
            } else if v.parse::<f64>().is_ok() {
                data.push_str(&format!(r#"<c r="{at}"><v>{v}</v></c>"#));
            } else {
                data.push_str(&format!(
                    r#"<c r="{at}" t="inlineStr"><is><t>{v}</t></is></c>"#
                ));
            }
        }
        data.push_str("</row>");
    }
    format!(r#"<worksheet xmlns="{S}"><sheetData>{data}</sheetData></worksheet>"#)
}

/// An XLSX file with the worksheets in `sheets`, each with the XML of `xml` and the state of
/// `state`.
fn workbook(sheets: &[(String, &str)]) -> Vec<u8> {
    let list: String = sheets
        .iter()
        .enumerate()
        .map(|(i, (_, state))| {
            format!(
                r#"<sheet name="S{n}" sheetId="{n}" state="{state}" r:id="rId{n}"/>"#,
                n = i + 1
            )
        })
        .collect();
    let rels: String = (1..=sheets.len())
        .map(|n| format!(r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#))
        .collect();
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), TYPES.to_string()),
        (
            "xl/workbook.xml".into(),
            format!(r#"<workbook xmlns="{S}" xmlns:r="{R}"><sheets>{list}</sheets></workbook>"#),
        ),
        (
            "_rels/.rels".into(),
            format!(
                r#"<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".into(),
            format!(r#"<Relationships xmlns="{REL}">{rels}</Relationships>"#),
        ),
    ];
    for (i, (xml, _)) in sheets.iter().enumerate() {
        parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), xml.clone()));
    }
    zip_owned(&parts)
}

/// An XLSX file with one worksheet for each item, each a list of rows.
pub fn xlsx(sheets: &[&[&[&str]]]) -> Vec<u8> {
    let sheets: Vec<(String, &str)> = sheets.iter().map(|s| (sheet(s), "visible")).collect();
    workbook(&sheets)
}

/// An XLSX file with one visible worksheet for each item of XML.
pub fn xlsx_raw(sheets: &[&str]) -> Vec<u8> {
    let sheets: Vec<(String, &str)> = sheets
        .iter()
        .map(|s| ((*s).to_string(), "visible"))
        .collect();
    workbook(&sheets)
}

/// An XLSX file with a visible worksheet, and a hidden worksheet with a formula whose cached
/// value is 42.
pub fn xlsx_hidden_formula() -> Vec<u8> {
    let formula = format!(
        r#"<worksheet xmlns="{S}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>hidden</t></is></c><c r="B1"><f>40+2</f><v>42</v></c></row></sheetData></worksheet>"#
    );
    workbook(&[(sheet(&[&["shown"]]), "visible"), (formula, "hidden")])
}

/// A CFB container with one stream of each name.
pub fn cfb(streams: &[&str]) -> Vec<u8> {
    let mut comp = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for name in streams {
        comp.create_stream(format!("/{name}"))
            .unwrap()
            .write_all(b"data")
            .unwrap();
    }
    comp.flush().unwrap();
    comp.into_inner().into_inner()
}

/// An Office file with a password: a CFB container with `EncryptionInfo` and `EncryptedPackage`.
pub fn encrypted() -> Vec<u8> {
    cfb(&["EncryptionInfo", "EncryptedPackage"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_columns() {
        assert_eq!(
            [0, 25, 26, 27, 701, 702].map(column),
            ["A", "Z", "AA", "AB", "ZZ", "AAA"].map(String::from)
        );
    }

    #[test]
    fn each_archive_holds_its_main_part() {
        for (bytes, part) in [
            (docx(&p("a")), "word/document.xml"),
            (pptx(&[("a", None)]), "ppt/presentation.xml"),
            (xlsx(&[&[&["a"]]]), "xl/workbook.xml"),
        ] {
            let a = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            assert!(a.index_for_name(part).is_some(), "{part}");
        }
    }
}
