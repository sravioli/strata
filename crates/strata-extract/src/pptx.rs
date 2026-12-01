//! The reader of PPTX (design 0102): the text and the notes of each slide, in the order of the
//! presentation.

use std::io::Read;

use crate::archive::Archive;
use crate::xml::{Ev, prefixed_attr, walk};
use crate::{Exit, Texts};

const PRESENTATION: &str = "ppt/presentation.xml";

/// The relationship ids of the slides, in the order of `p:sldIdLst`.
fn slide_ids(r: &mut dyn Read) -> Result<Vec<String>, Exit> {
    let mut ids = Vec::new();
    let mut in_list = false;
    walk(r, |ev| {
        match ev {
            Ev::Open("sldIdLst", _) => in_list = true,
            Ev::Close("sldIdLst") => in_list = false,
            Ev::Open("sldId", e) if in_list => {
                ids.push(prefixed_attr(e, "id").ok_or(Exit::MalformedFile)?);
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(ids)
}

/// The text of a slide or of its notes: the text of each run, and a newline for each line break
/// and at the end of each paragraph. A field (`a:fld`, a slide number or a date) gives no text.
fn slide_text(r: &mut dyn Read) -> Result<String, Exit> {
    let mut text = String::new();
    let (mut in_t, mut in_fld) = (false, 0usize);
    walk(r, |ev| {
        match ev {
            Ev::Open("t", _) => in_t = true,
            Ev::Close("t") => in_t = false,
            Ev::Open("fld", _) => in_fld += 1,
            Ev::Close("fld") => in_fld = in_fld.saturating_sub(1),
            Ev::Open("br", _) => text.push('\n'),
            Ev::Close("p") => text.push('\n'),
            Ev::Text(t) if in_t && in_fld == 0 => text.push_str(t),
            _ => {}
        }
        Ok(())
    })?;
    Ok(text)
}

/// One location `slide` for each slide. A relationship that points to no part is a malformed
/// file.
pub fn read(archive: &mut Archive<'_>) -> Result<Texts, Exit> {
    let ids = archive
        .read(PRESENTATION, slide_ids)?
        .ok_or(Exit::MalformedFile)?;
    let rels = archive.rels(PRESENTATION)?;
    let mut texts = Texts::empty();
    for id in ids {
        let (_, slide) = rels.get(&id).ok_or(Exit::MalformedFile)?;
        texts.next();
        let text = archive
            .read(slide, slide_text)?
            .ok_or(Exit::MalformedFile)?;
        texts.push(&text)?;
        let notes = archive.rels(slide)?;
        if let Some((_, part)) = notes.values().find(|(typ, _)| typ.ends_with("/notesSlide")) {
            let text = archive.read(part, slide_text)?.ok_or(Exit::MalformedFile)?;
            texts.push(&text)?;
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn slides(bytes: &[u8]) -> Result<Vec<String>, Exit> {
        let mut a = Archive::open(bytes).unwrap();
        read(&mut a).map(Texts::into_parts)
    }

    #[test]
    fn tc_102_02_a_slide_with_no_text() {
        let bytes = fixtures::pptx(&[("one", None), ("", None), ("three", None)]);
        assert_eq!(slides(&bytes).unwrap(), ["one\n", "", "three\n"]);
    }

    #[test]
    fn the_notes_follow_the_text_of_their_slide() {
        let bytes = fixtures::pptx(&[("one", Some("said")), ("two", None)]);
        assert_eq!(slides(&bytes).unwrap(), ["one\nsaid\n", "two\n"]);
    }

    #[test]
    fn the_order_of_the_presentation_and_a_hidden_slide() {
        let bytes = fixtures::pptx_ordered(&[("first", 2), ("second", 1)], true);
        assert_eq!(slides(&bytes).unwrap(), ["second\n", "first\n"]);
    }

    #[test]
    fn breaks_and_no_fields() {
        let slide = r#"<p:sld><a:p><a:r><a:t>a</a:t></a:r><a:br/><a:r><a:t>b</a:t></a:r><a:fld type="slidenum"><a:t>7</a:t></a:fld></a:p></p:sld>"#;
        assert_eq!(slide_text(&mut slide.as_bytes()).unwrap(), "a\nb\n");
    }

    #[test]
    fn a_relationship_to_a_missing_part() {
        let bytes = fixtures::pptx_without(&[("one", None)], "ppt/slides/slide1.xml");
        assert_eq!(slides(&bytes), Err(Exit::MalformedFile));
    }
}
