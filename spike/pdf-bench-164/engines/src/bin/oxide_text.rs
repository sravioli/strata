//! pdf_oxide as a command: the PDF on standard input, the text on standard output, a form feed
//! after each page. Exit 1 on an error of the engine.
use std::io::{Read, Write};

fn main() {
    let mut data = Vec::new();
    std::io::stdin().read_to_end(&mut data).expect("stdin");
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let doc = pdf_oxide::PdfDocument::from_bytes(data)?;
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for i in 0..doc.page_count()? {
            out.write_all(doc.extract_text(i)?.as_bytes())?;
            out.write_all(b"\x0c")?;
        }
        Ok(out.flush()?)
    };
    if let Err(e) = run() {
        eprintln!("pdf_oxide error: {e}");
        std::process::exit(1);
    }
}
