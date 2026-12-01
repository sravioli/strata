//! The ZIP archives of DOCX, PPTX and XLSX (design 0102): the format from the central directory,
//! and the archive limit of 0007.

use std::cell::Cell;
use std::collections::HashMap;
use std::io::{self, Cursor, Read};

use zip::ZipArchive;
use zip::result::ZipError;

use crate::Exit;
use crate::xml::{Ev, attr, walk};

/// The limit of the expanded bytes of one archive (0007).
pub const MAX_EXPANDED: u64 = 500 * 1024 * 1024;

/// The Office formats, from the names of their main parts (ECMA-376).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Office {
    Docx,
    Pptx,
    Xlsx,
}

/// The error of a reader at the archive limit, so the caller can tell it from a malformed file.
#[derive(Debug)]
struct TooLarge;

impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the archive expands above its limit")
    }
}

impl std::error::Error for TooLarge {}

/// The class of an I/O error of a part: the archive limit, or a malformed file. `zip` also fails
/// a read when an entry expands beyond its declared size; that is a malformed file.
pub fn io_exit(e: &io::Error) -> Exit {
    if e.get_ref().is_some_and(|i| i.is::<TooLarge>()) {
        Exit::ArchiveTooLarge
    } else {
        Exit::MalformedFile
    }
}

/// A reader of one part that adds its bytes to the count of the archive.
struct Counted<'c, R> {
    inner: R,
    count: &'c Cell<u64>,
    limit: u64,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        let count = self.count.get().saturating_add(n as u64);
        self.count.set(count);
        if count > self.limit {
            return Err(io::Error::other(TooLarge));
        }
        Ok(n)
    }
}

/// One archive in memory, with the count of its decompressed bytes.
pub struct Archive<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    count: Cell<u64>,
    limit: u64,
}

impl<'a> Archive<'a> {
    /// Reads the central directory only. A directory that `zip` cannot read is a malformed file.
    pub fn open(bytes: &'a [u8]) -> Result<Self, Exit> {
        let zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Exit::MalformedFile)?;
        Ok(Archive {
            zip,
            count: Cell::new(0),
            limit: MAX_EXPANDED,
        })
    }

    /// The Office format, from the names in the central directory. No entry is decompressed.
    pub fn office(&self) -> Option<Office> {
        [
            ("word/document.xml", Office::Docx),
            ("ppt/presentation.xml", Office::Pptx),
            ("xl/workbook.xml", Office::Xlsx),
        ]
        .into_iter()
        .find(|(name, _)| self.zip.index_for_name(name).is_some())
        .map(|(_, office)| office)
    }

    /// Check 1 of the archive limit: the declared sizes of all entries. A sum that overflows is
    /// above the limit.
    pub fn check_declared(&self) -> Result<(), Exit> {
        match self.zip.decompressed_size() {
            Some(n) if n <= u128::from(self.limit) => Ok(()),
            _ => Err(Exit::ArchiveTooLarge),
        }
    }

    /// The names of the entries.
    pub fn names(&self) -> Vec<String> {
        self.zip
            .file_names()
            .filter_map(Result::ok)
            .map(Into::into)
            .collect()
    }

    /// Calls `f` with the part `name`, streamed through the counter of check 2. `None` when the
    /// archive has no such part.
    pub fn read<T>(
        &mut self,
        name: &str,
        f: impl FnOnce(&mut dyn Read) -> Result<T, Exit>,
    ) -> Result<Option<T>, Exit> {
        let file = match self.zip.by_name(name) {
            Ok(file) => file,
            Err(ZipError::FileNotFound) => return Ok(None),
            // An entry encrypted in the ZIP itself (ZipCrypto or AES).
            Err(ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED)) => {
                return Err(Exit::EncryptedFile);
            }
            Err(_) => return Err(Exit::MalformedFile),
        };
        let mut part = Counted {
            inner: file,
            count: &self.count,
            limit: self.limit,
        };
        f(&mut part).map(Some)
    }

    /// The relationships of the part `source` (Open Packaging Conventions): each `Id` with its
    /// type and the path of its target in the archive. An empty map when the part has none.
    pub fn rels(&mut self, source: &str) -> Result<HashMap<String, (String, String)>, Exit> {
        let (dir, file) = source.rsplit_once('/').unwrap_or(("", source));
        let rels = if dir.is_empty() {
            format!("_rels/{file}.rels")
        } else {
            format!("{dir}/_rels/{file}.rels")
        };
        let map = self.read(&rels, |r| {
            let mut map = HashMap::new();
            walk(r, |ev| {
                if let Ev::Open("Relationship", e) = ev
                    && let (Some(id), Some(target)) = (attr(e, "Id"), attr(e, "Target"))
                {
                    let typ = attr(e, "Type").unwrap_or_default();
                    map.insert(id, (typ, resolve(dir, &target)));
                }
                Ok(())
            })?;
            Ok(map)
        })?;
        Ok(map.unwrap_or_default())
    }

    #[cfg(test)]
    fn with_limit(mut self, limit: u64) -> Self {
        self.limit = limit;
        self
    }
}

/// A segment of a URI with each `%XX` decoded. A segment that is not UTF-8 after the decoding
/// stays as it is.
fn decode(seg: &str) -> String {
    let b = seg.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| seg.to_owned())
}

/// The path in the archive of the target of a relationship of a part in `dir`. A target that
/// starts with `/` is from the root. A target is a URI, so each `%XX` is decoded.
fn resolve(dir: &str, target: &str) -> String {
    let mut parts: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|s| !s.is_empty()).collect()
    };
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts
        .iter()
        .map(|s| decode(s))
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn read_all(a: &mut Archive<'_>, name: &str) -> Result<Option<usize>, Exit> {
        a.read(name, |r| {
            let mut v = Vec::new();
            r.read_to_end(&mut v).map_err(|e| io_exit(&e))?;
            Ok(v.len())
        })
    }

    #[test]
    fn the_format_comes_from_the_names_of_the_main_parts() {
        for (bytes, want) in [
            (fixtures::docx(&fixtures::p("a")), Some(Office::Docx)),
            (fixtures::pptx(&[("a", None)]), Some(Office::Pptx)),
            (fixtures::xlsx(&[&[&["a"]]]), Some(Office::Xlsx)),
            (fixtures::zip(&[("readme.txt", "a")]), None),
        ] {
            assert_eq!(Archive::open(&bytes).unwrap().office(), want);
        }
    }

    #[test]
    fn a_directory_that_zip_cannot_read_is_malformed() {
        assert_eq!(
            Archive::open(b"PK\x03\x04 not an archive").err(),
            Some(Exit::MalformedFile)
        );
    }

    #[test]
    fn a_declared_sum_above_the_limit_or_that_overflows() {
        let bytes = fixtures::zip(&[("a", "12345"), ("b", "12345")]);
        let a = Archive::open(&bytes).unwrap();
        assert_eq!(a.check_declared(), Ok(()));
        assert_eq!(a.with_limit(9).check_declared(), Err(Exit::ArchiveTooLarge));
        // Two entries of almost 4 GB each. A sum of `u64` sizes in `u128` cannot overflow, so
        // the arm of an overflow has no test.
        let big = fixtures::with_declared_size(
            &fixtures::zip(&[("a", "x"), ("b", "y")]),
            None,
            0xFFFF_FFF0,
        );
        assert_eq!(
            Archive::open(&big).unwrap().check_declared(),
            Err(Exit::ArchiveTooLarge)
        );
    }

    #[test]
    fn the_counter_stops_inside_one_part_and_across_two() {
        let bytes = fixtures::zip(&[("a", "123456"), ("b", "123456")]);
        let mut one = Archive::open(&bytes).unwrap().with_limit(5);
        assert_eq!(read_all(&mut one, "a"), Err(Exit::ArchiveTooLarge));
        let mut two = Archive::open(&bytes).unwrap().with_limit(10);
        assert_eq!(read_all(&mut two, "a"), Ok(Some(6)));
        assert_eq!(read_all(&mut two, "b"), Err(Exit::ArchiveTooLarge));
        assert_eq!(read_all(&mut two, "missing"), Ok(None));
    }

    #[test]
    fn an_entry_with_a_password_in_the_zip_is_encrypted() {
        let bytes = fixtures::zip_with_password(&[("word/document.xml", "<w:document/>")]);
        let mut a = Archive::open(&bytes).unwrap();
        assert_eq!(
            read_all(&mut a, "word/document.xml"),
            Err(Exit::EncryptedFile)
        );
    }

    #[test]
    fn an_entry_beyond_its_declared_size_is_malformed() {
        let bytes = fixtures::with_declared_size(&fixtures::zip(&[("a", "123456")]), None, 2);
        let mut a = Archive::open(&bytes).unwrap();
        assert_eq!(a.check_declared(), Ok(()));
        assert_eq!(read_all(&mut a, "a"), Err(Exit::MalformedFile));
    }

    #[test]
    fn a_target_resolves_from_the_folder_of_its_part() {
        assert_eq!(resolve("ppt", "slides/slide1.xml"), "ppt/slides/slide1.xml");
        assert_eq!(
            resolve("ppt/slides", "../notesSlides/n1.xml"),
            "ppt/notesSlides/n1.xml"
        );
        assert_eq!(resolve("ppt", "/ppt/slides/s.xml"), "ppt/slides/s.xml");
        assert_eq!(resolve("", "word/document.xml"), "word/document.xml");
        assert_eq!(
            resolve("ppt", "slides/slide%201.xml"),
            "ppt/slides/slide 1.xml"
        );
        assert_eq!(resolve("ppt", "a%C3%A9%2.xml"), "ppt/aé%2.xml");
    }
}
