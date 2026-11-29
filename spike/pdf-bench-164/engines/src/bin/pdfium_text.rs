//! PDFium as a command: the PDF on standard input, the text on standard output, a form feed after
//! each page. `PDFIUM_LIB` names the folder of `libpdfium.so`. Exit 1 on an error of the engine.
use pdfium_render::prelude::*;
use std::io::{Read, Write};

fn main() {
    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data).expect("stdin");
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::var("PDFIUM_LIB").unwrap_or_else(|_| "/pdfium".into());
        let pdfium = Pdfium::new(Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir))?);
        let doc = pdfium.load_pdf_from_byte_slice(&data, None)?;
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for page in doc.pages().iter() {
            out.write_all(page.text()?.all().as_bytes())?;
            out.write_all(b"\x0c")?;
        }
        Ok(out.flush()?)
    };
    if let Err(e) = run() {
        eprintln!("pdfium error: {e}");
        std::process::exit(1);
    }
}
