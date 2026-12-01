//! The reader of XLSX (design 0102): one location `sheet` for each worksheet, in the order of the
//! workbook. `calamine` reads the archive itself, after check 1 of the archive limit.

use std::io::Cursor;

use calamine::{Data, Reader, SheetType, Xlsx, open_workbook_from_rs};

use crate::{Exit, Texts};

/// The text of each worksheet: one line for each row with a value, and a tab between cells.
/// Empty cells at the end of a row give nothing. A chart sheet gets no number.
pub fn read(bytes: &[u8]) -> Result<Texts, Exit> {
    let mut book: Xlsx<_> =
        open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| Exit::MalformedFile)?;
    let names: Vec<String> = book
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| s.name.clone())
        .collect();
    let mut texts = Texts::empty();
    for name in names {
        let range = book
            .worksheet_range(&name)
            .map_err(|_| Exit::MalformedFile)?;
        texts.next();
        for row in range.rows() {
            let used = row
                .iter()
                .rposition(|c| !matches!(c, Data::Empty))
                .map_or(0, |i| i + 1);
            if used == 0 {
                continue;
            }
            let line: Vec<String> = row[..used].iter().map(ToString::to_string).collect();
            texts.push(&line.join("\t"))?;
            texts.push("\n")?;
        }
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn tc_102_03_two_worksheets() {
        let bytes = fixtures::xlsx(&[&[&["a", "1"], &["b", ""]], &[&["", "c"], &[], &["d"]]]);
        assert_eq!(
            read(&bytes).unwrap().into_parts(),
            ["a\t1\nb\n", "\tc\nd\n"]
        );
    }

    #[test]
    fn a_hidden_worksheet_and_a_formula_with_its_cached_value() {
        let bytes = fixtures::xlsx_hidden_formula();
        assert_eq!(
            read(&bytes).unwrap().into_parts(),
            ["shown\n", "hidden\t42\n"]
        );
    }

    #[test]
    fn a_workbook_that_calamine_cannot_read_is_malformed() {
        let bytes = fixtures::zip(&[("xl/workbook.xml", "<workbook")]);
        assert_eq!(read(&bytes).err(), Some(Exit::MalformedFile));
    }
}
