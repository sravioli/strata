//! A stream of XML events with the names and the text that the readers of design 0102 need.
//! Names are local names: the readers do not depend on the prefixes of a file.

use std::borrow::Cow;
use std::io::{BufReader, Read};

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::Exit;
use crate::archive::io_exit;

/// One event of `walk`. An empty element gives `Open` and then `Close`.
pub enum Ev<'a> {
    Open(&'a str, &'a BytesStart<'a>),
    Close(&'a str),
    Text(&'a str),
}

/// The value of the attribute with the local name `local`, unescaped.
pub fn attr(e: &BytesStart<'_>, local: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == local)
        .and_then(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(Cow::into_owned)
        })
}

/// The value of the attribute with the local name `local` and a prefix, for example `r:id`.
pub fn prefixed_attr(e: &BytesStart<'_>, local: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.prefix().is_some() && a.key.local_name().as_ref() == local)
        .and_then(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(Cow::into_owned)
        })
}

/// The class of an error of `quick-xml`.
fn xml_exit(e: &quick_xml::Error) -> Exit {
    match e {
        quick_xml::Error::Io(io) => io_exit(io),
        _ => Exit::MalformedFile,
    }
}

/// The text of a reference: a character reference, or one of the five entities of XML. Each
/// other entity needs a DTD, which an Office part does not have.
fn reference(name: &str) -> Option<Cow<'static, str>> {
    if let Some(num) = name.strip_prefix('#') {
        let n = match num.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(n).map(|c| Cow::Owned(c.to_string()));
    }
    Some(Cow::Borrowed(match name {
        "lt" => "<",
        "gt" => ">",
        "amp" => "&",
        "apos" => "'",
        "quot" => "\"",
        _ => return None,
    }))
}

/// Streams the XML of `r` to `f`. XML that is not well-formed is a malformed file. The content of
/// `mc:Fallback` (Markup Compatibility) is a second copy of its `mc:Choice`, for example a text
/// box of Word as VML, so `f` does not get it.
pub fn walk(r: impl Read, mut f: impl FnMut(Ev<'_>) -> Result<(), Exit>) -> Result<(), Exit> {
    let mut reader = Reader::from_reader(BufReader::new(r));
    reader.config_mut().expand_empty_elements = true;
    let mut buf = Vec::new();
    let mut fallback = 0usize;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| xml_exit(&e))?;
        match &event {
            // Office parts need no DTD, and a DTD can expand its entities (0048).
            Event::DocType(_) => return Err(Exit::MalformedFile),
            Event::Start(e) if e.local_name().as_ref() == "Fallback" => fallback += 1,
            Event::End(e) if e.local_name().as_ref() == "Fallback" => {
                fallback = fallback.saturating_sub(1);
                buf.clear();
                continue;
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
        if fallback > 0 {
            buf.clear();
            continue;
        }
        match event {
            Event::Start(e) => f(Ev::Open(e.local_name().as_ref(), &e))?,
            Event::End(e) => f(Ev::Close(e.local_name().as_ref()))?,
            Event::Text(t) => f(Ev::Text(&t.xml10_content()))?,
            Event::CData(c) => f(Ev::Text(&c.xml10_content()))?,
            Event::GeneralRef(r) => {
                let text = reference(&r.into_inner()).ok_or(Exit::MalformedFile)?;
                f(Ev::Text(&text))?;
            }
            _ => {}
        }
        buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(xml: &str) -> Result<String, Exit> {
        let mut out = String::new();
        walk(xml.as_bytes(), |ev| {
            match ev {
                Ev::Open(n, _) => out.push_str(&format!("<{n}>")),
                Ev::Close(n) => out.push_str(&format!("</{n}>")),
                Ev::Text(t) => out.push_str(t),
            }
            Ok(())
        })?;
        Ok(out)
    }

    #[test]
    fn names_are_local_and_references_resolve() {
        assert_eq!(
            texts("<w:p><w:t>a &amp; b &#x41;&#66;</w:t><w:br/></w:p>").unwrap(),
            "<p><t>a & b AB</t><br></br></p>"
        );
    }

    #[test]
    fn the_content_of_a_fallback_is_skipped() {
        let xml = "<p><mc:AlternateContent><mc:Choice><t>box</t></mc:Choice><mc:Fallback><t>box</t><mc:Fallback><t>x</t></mc:Fallback></mc:Fallback></mc:AlternateContent><t>after</t></p>";
        assert_eq!(
            texts(xml).unwrap(),
            "<p><AlternateContent><Choice><t>box</t></Choice></AlternateContent><t>after</t></p>"
        );
    }

    #[test]
    fn xml_that_is_not_well_formed_is_malformed() {
        assert_eq!(texts("<a><b></a>"), Err(Exit::MalformedFile));
        assert_eq!(texts("<a>&custom;</a>"), Err(Exit::MalformedFile));
    }

    #[test]
    fn a_dtd_is_malformed_with_no_reference_to_its_entities() {
        let dtd = r#"<?xml version="1.0"?><!DOCTYPE a [<!ENTITY x "y">]><a>text</a>"#;
        assert_eq!(texts(dtd), Err(Exit::MalformedFile));
    }

    #[test]
    fn an_attribute_by_its_local_name_or_with_a_prefix() {
        let mut seen = Vec::new();
        walk(
            &b"<s id=\"256\" r:id=\"rId2\" w:val=\"a&amp;b\"/>"[..],
            |ev| {
                if let Ev::Open(_, e) = ev {
                    seen.push(attr(e, "val"));
                    seen.push(prefixed_attr(e, "id"));
                    seen.push(attr(e, "none"));
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seen, [Some("a&b".into()), Some("rId2".into()), None]);
    }
}
