//! The reader of DOCX (design 0102): the text of the body, in sections that start at a paragraph
//! with the outline level 0, and the text of the other parts.

use std::collections::HashMap;
use std::io::Read;

use crate::archive::Archive;
use crate::xml::{Ev, attr, walk};
use crate::{Exit, Texts};

/// The kinds of a note, with the element of its reference in the body and of the item in its part.
const NOTES: [(&str, &str, &str); 3] = [
    ("footnoteReference", "word/footnotes.xml", "footnote"),
    ("endnoteReference", "word/endnotes.xml", "endnote"),
    ("commentReference", "word/comments.xml", "comment"),
];

/// One paragraph while its XML is open.
#[derive(Default)]
struct Para {
    text: String,
    style: Option<String>,
    level: Option<String>,
    /// The references of notes in the paragraph: the index in `NOTES` and the id.
    refs: Vec<(usize, String)>,
}

/// What `Runs::event` finished.
enum Done {
    /// A paragraph, and true when it is in no other paragraph and in no table cell.
    Para(Para, bool),
    CellEnd,
    RowEnd,
}

/// The rules of the text of the body, for each part of a DOCX file.
#[derive(Default)]
struct Runs {
    paras: Vec<Para>,
    in_t: bool,
    in_ppr: usize,
    in_cell: usize,
}

impl Runs {
    fn event(&mut self, ev: &Ev<'_>) -> Option<Done> {
        match *ev {
            Ev::Open("p", _) => self.paras.push(Para::default()),
            Ev::Open("pPr", _) => self.in_ppr += 1,
            Ev::Close("pPr") => self.in_ppr = self.in_ppr.saturating_sub(1),
            Ev::Open("t", _) => self.in_t = true,
            Ev::Close("t") => self.in_t = false,
            Ev::Open("tc", _) => self.in_cell += 1,
            Ev::Close("tc") => {
                self.in_cell = self.in_cell.saturating_sub(1);
                return Some(Done::CellEnd);
            }
            Ev::Close("tr") => return Some(Done::RowEnd),
            Ev::Close("p") => {
                let mut para = self.paras.pop()?;
                para.text.push('\n');
                // A paragraph in no other paragraph and in no table cell can start a section.
                let top = self.paras.is_empty() && self.in_cell == 0;
                return Some(Done::Para(para, top));
            }
            _ => {}
        }
        let para = self.paras.last_mut()?;
        match *ev {
            Ev::Text(t) if self.in_t => para.text.push_str(t),
            Ev::Open("pStyle", e) if self.in_ppr > 0 => para.style = attr(e, "val"),
            Ev::Open("outlineLvl", e) if self.in_ppr > 0 => para.level = attr(e, "val"),
            // A `tab` in `pPr` is a tab stop, not a character.
            Ev::Open("tab", _) if self.in_ppr == 0 => para.text.push('\t'),
            Ev::Open("br" | "cr", _) => para.text.push('\n'),
            Ev::Open(name, e) => {
                if let Some(i) = NOTES.iter().position(|(r, ..)| *r == name)
                    && let Some(id) = attr(e, "id")
                {
                    para.refs.push((i, id));
                }
            }
            _ => {}
        }
        None
    }
}

/// Adds the end of a table cell or row to `out`. The end of the last paragraph of a cell gives no
/// newline, so one row of a table is one line.
fn table_end(out: &mut String, done: &Done) {
    match done {
        Done::CellEnd => {
            if out.ends_with('\n') {
                out.pop();
            }
            out.push('\t');
        }
        Done::RowEnd => out.push('\n'),
        Done::Para(..) => {}
    }
}

/// Each style of `word/styles.xml`: its parent style (`basedOn`) and its outline level.
type Styles = HashMap<String, (Option<String>, Option<String>)>;

/// The outline level of each style of `word/styles.xml`, with the chain of `basedOn`.
fn style_levels(r: &mut dyn Read) -> Result<Styles, Exit> {
    let mut styles = HashMap::new();
    let mut current: Option<String> = None;
    walk(r, |ev| {
        match ev {
            Ev::Open("style", e) => {
                current = attr(e, "styleId");
                if let Some(id) = &current {
                    styles.insert(id.clone(), (None, None));
                }
            }
            Ev::Close("style") => current = None,
            Ev::Open("basedOn", e) => {
                if let Some(s) = current.as_ref().and_then(|id| styles.get_mut(id)) {
                    s.0 = attr(e, "val");
                }
            }
            Ev::Open("outlineLvl", e) => {
                if let Some(s) = current.as_ref().and_then(|id| styles.get_mut(id)) {
                    s.1 = attr(e, "val");
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(styles)
}

/// The outline level of a style, from the style or its parents, to a depth of 10.
fn level_of<'s>(styles: &'s Styles, mut style: Option<&'s str>) -> Option<String> {
    for _ in 0..10 {
        let (based_on, level) = styles.get(style?)?;
        if level.is_some() {
            return level.clone();
        }
        style = based_on.as_deref();
    }
    None
}

/// The text of each item of a part of notes, by its id.
fn notes(r: &mut dyn Read, item: &str) -> Result<HashMap<String, String>, Exit> {
    let mut items = HashMap::new();
    let mut id: Option<String> = None;
    let mut text = String::new();
    let mut runs = Runs::default();
    walk(r, |ev| {
        match ev {
            Ev::Open(name, e) if name == item => {
                id = attr(e, "id");
                text.clear();
            }
            Ev::Close(name) if name == item => {
                if let Some(id) = id.take() {
                    items.insert(id, std::mem::take(&mut text));
                }
            }
            _ => match runs.event(&ev) {
                Some(Done::Para(p, _)) => text.push_str(&p.text),
                Some(done) => table_end(&mut text, &done),
                None => {}
            },
        }
        Ok(())
    })?;
    Ok(items)
}

/// The text of a part with no sections: a header or a footer.
fn part_text(r: &mut dyn Read) -> Result<String, Exit> {
    let mut text = String::new();
    let mut runs = Runs::default();
    walk(r, |ev| {
        match runs.event(&ev) {
            Some(Done::Para(p, _)) => text.push_str(&p.text),
            Some(done) => table_end(&mut text, &done),
            None => {}
        }
        Ok(())
    })?;
    Ok(text)
}

/// The sections of a DOCX file.
pub fn read(archive: &mut Archive<'_>) -> Result<Texts, Exit> {
    let styles = archive
        .read("word/styles.xml", style_levels)?
        .unwrap_or_default();
    let mut texts = Texts::new();
    // The references of notes, in the order of the body, with the index of their section.
    let mut refs: Vec<(usize, usize, String)> = Vec::new();
    let body = archive.read("word/document.xml", |r| {
        let mut runs = Runs::default();
        walk(r, |ev| {
            match runs.event(&ev) {
                Some(Done::Para(p, top)) => {
                    let level = p
                        .level
                        .clone()
                        .or_else(|| level_of(&styles, p.style.as_deref()));
                    if top && level.as_deref() == Some("0") && texts.has_text() {
                        texts.next();
                    }
                    let section = texts.count() - 1;
                    refs.extend(p.refs.into_iter().map(|(i, id)| (section, i, id)));
                    texts.push(&p.text)?;
                }
                Some(Done::CellEnd) => texts.end_cell()?,
                Some(Done::RowEnd) => texts.push("\n")?,
                None => {}
            }
            Ok(())
        })
    })?;
    body.ok_or(Exit::MalformedFile)?;
    // The notes of each section go after its body, in the order of their references.
    for (i, &(_, part, item)) in NOTES.iter().enumerate() {
        if !refs.iter().any(|(_, k, _)| *k == i) {
            continue;
        }
        let items = archive.read(part, |r| notes(r, item))?.unwrap_or_default();
        for (section, _, id) in refs.iter().filter(|(_, k, _)| *k == i) {
            if let Some(text) = items.get(id) {
                texts.push_at(*section, text)?;
            }
        }
    }
    // Each header and each footer goes into section 1, one time.
    let mut others: Vec<String> = archive
        .names()
        .into_iter()
        .filter(|n| {
            n.strip_prefix("word/")
                .and_then(|f| f.strip_suffix(".xml"))
                .is_some_and(|f| {
                    let digits = f.trim_start_matches("header").trim_start_matches("footer");
                    digits.len() < f.len() && digits.bytes().all(|b| b.is_ascii_digit())
                })
        })
        .collect();
    others.sort();
    for name in others {
        if let Some(text) = archive.read(&name, part_text)? {
            texts.push_at(0, &text)?;
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{self, h1, p};

    fn sections(bytes: &[u8]) -> Vec<String> {
        let mut a = Archive::open(bytes).unwrap();
        read(&mut a).unwrap().into_parts()
    }

    #[test]
    fn tc_102_01_sections_at_headings_of_level_1() {
        let body = [p("intro"), h1("One"), p("alpha"), h1("Two"), p("bravo")].concat();
        assert_eq!(
            sections(&fixtures::docx(&body)),
            ["intro\n", "One\nalpha\n", "Two\nbravo\n"]
        );
    }

    #[test]
    fn a_file_that_starts_with_a_heading() {
        let body = [h1("One"), p("alpha"), h1("Two")].concat();
        assert_eq!(sections(&fixtures::docx(&body)), ["One\nalpha\n", "Two\n"]);
    }

    #[test]
    fn a_file_with_no_heading_is_one_section() {
        let body = [p("alpha"), p("bravo")].concat();
        assert_eq!(sections(&fixtures::docx(&body)), ["alpha\nbravo\n"]);
    }

    #[test]
    fn a_heading_from_a_style_in_another_language_and_its_parent() {
        let styles = r#"<w:styles xmlns:w="w">
            <w:style w:styleId="berschrift1"><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
            <w:style w:styleId="Mine"><w:basedOn w:val="berschrift1"/></w:style>
            <w:style w:styleId="Loop"><w:basedOn w:val="Loop"/></w:style></w:styles>"#;
        let para = |style: &str, text: &str| {
            format!(
                r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
            )
        };
        let body = [
            p("a"),
            para("berschrift1", "b"),
            p("c"),
            para("Mine", "d"),
            para("Loop", "e"),
        ]
        .concat();
        let bytes = fixtures::docx_with(&body, &[("word/styles.xml", styles)]);
        assert_eq!(sections(&bytes), ["a\n", "b\nc\n", "d\ne\n"]);
    }

    #[test]
    fn the_outline_level_of_the_paragraph_wins() {
        let body = [
            p("a"),
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:outlineLvl w:val="1"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#.into(),
            r#"<w:p><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:r><w:t>c</w:t></w:r></w:p>"#.into(),
        ]
        .concat();
        assert_eq!(sections(&fixtures::docx(&body)), ["a\nb\n", "c\n"]);
    }

    #[test]
    fn a_table_row_is_one_line() {
        let cell = |t: &str| format!("<w:tc>{}</w:tc>", p(t));
        let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
        let body = format!(
            "{}<w:tbl>{}{}</w:tbl>{}",
            p("x"),
            row("a", "b"),
            row("c", "d"),
            p("y")
        );
        assert_eq!(sections(&fixtures::docx(&body)), ["x\na\tb\t\nc\td\t\ny\n"]);
    }

    #[test]
    fn a_heading_in_a_table_starts_no_section() {
        let body = format!(
            "{}<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
            p("a"),
            h1("Totals")
        );
        assert_eq!(sections(&fixtures::docx(&body)), ["a\nTotals\t\n"]);
    }

    #[test]
    fn tabs_breaks_and_text_boxes() {
        let body = r#"<w:p><w:pPr><w:tabs><w:tab w:val="left"/></w:tabs></w:pPr><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t><w:pict><w:txbxContent><w:p><w:r><w:t>box</w:t></w:r></w:p></w:txbxContent></w:pict></w:r></w:p>"#;
        assert_eq!(sections(&fixtures::docx(body)), ["box\na\tb\nc\n"]);
    }

    #[test]
    fn no_removed_text_and_no_field_codes() {
        let body = r#"<w:p><w:r><w:t>kept</w:t></w:r><w:del><w:r><w:delText>gone</w:delText></w:r></w:del><w:r><w:instrText> PAGE </w:instrText></w:r></w:p>"#;
        assert_eq!(sections(&fixtures::docx(body)), ["kept\n"]);
    }

    #[test]
    fn tc_102_11_headers_notes_and_comments() {
        let body = [
            p("intro"),
            h1("Two"),
            r#"<w:p><w:r><w:t>text</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:r><w:commentReference w:id="0"/></w:r></w:p>"#.into(),
        ]
        .concat();
        let bytes = fixtures::docx_with(
            &body,
            &[
                (
                    "word/header1.xml",
                    &format!("<w:hdr>{}</w:hdr>", p("header")),
                ),
                (
                    "word/footer2.xml",
                    &format!("<w:ftr>{}</w:ftr>", p("footer")),
                ),
                (
                    "word/footnotes.xml",
                    &format!(
                        r#"<w:footnotes><w:footnote w:id="-1">{}</w:footnote><w:footnote w:id="2">{}</w:footnote></w:footnotes>"#,
                        p("sep"),
                        p("note")
                    ),
                ),
                (
                    "word/comments.xml",
                    &format!(
                        r#"<w:comments><w:comment w:id="0">{}</w:comment><w:comment w:id="9">{}</w:comment></w:comments>"#,
                        p("remark"),
                        p("lost")
                    ),
                ),
            ],
        );
        assert_eq!(
            sections(&bytes),
            ["intro\nfooter\nheader\n", "Two\ntext\nnote\nremark\n"]
        );
    }

    #[test]
    fn broken_xml_or_no_body_is_malformed() {
        let broken = fixtures::docx_with(
            "",
            &[("word/document.xml", "<w:document><w:body></w:document>")],
        );
        let mut a = Archive::open(&broken).unwrap();
        assert_eq!(read(&mut a).err(), Some(Exit::MalformedFile));
    }
}
