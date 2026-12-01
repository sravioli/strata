//! The reader of XLSX (design 0102): one location `sheet` for each worksheet, in the order of the
//! workbook. `calamine` reads the archive itself, after check 1 of the archive limit.

use std::io::Cursor;

use calamine::{Data, Reader, SheetType, Xlsx, open_workbook_from_rs};

use crate::{Exit, Texts};

/// The text of each worksheet: one line for each row with a value, and a tab between cells.
/// The reader streams the cells, so a sparse worksheet does not become a dense grid in memory.
/// A chart sheet gets no number.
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
        texts.next();
        let mut cells = book
            .worksheet_cells_reader(&name)
            .map_err(|_| Exit::MalformedFile)?;
        // The row of the line, and the column after its last cell.
        let mut at: Option<(u32, u32)> = None;
        while let Some(cell) = cells.next_cell().map_err(|_| Exit::MalformedFile)? {
            let value = Data::from(cell.get_value().clone()).to_string();
            if value.is_empty() {
                continue;
            }
            let (row, col) = cell.get_position();
            let gap = match at {
                Some((r, next)) if r == row => col.saturating_sub(next) + 1,
                Some(_) => {
                    texts.push("\n")?;
                    col
                }
                None => col,
            };
            // shortcut: a gap of empty cells gives one tab each, up to the 16384 columns of
            // a row; the text limit bounds the total.
            for _ in 0..gap {
                texts.push("\t")?;
            }
            texts.push(&value)?;
            at = Some((row, col + 1));
        }
        if at.is_some() {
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
    fn a_sparse_worksheet_streams() {
        let far = format!(
            r#"<worksheet xmlns="{}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>a</t></is></c></row><row r="1000000"><c r="CV1000000" t="inlineStr"><is><t>z</t></is></c></row></sheetData></worksheet>"#,
            "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
        );
        let bytes = fixtures::xlsx_raw(&[&far]);
        let want = format!("a\n{}z\n", "\t".repeat(99));
        assert_eq!(read(&bytes).unwrap().into_parts(), [want]);
    }

    #[test]
    fn a_workbook_that_calamine_cannot_read_is_malformed() {
        let bytes = fixtures::zip(&[("xl/workbook.xml", "<workbook")]);
        assert_eq!(read(&bytes).err(), Some(Exit::MalformedFile));
    }
}
