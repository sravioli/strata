//! `strata-extract`: one file on standard input, one JSON document on standard output (0007).
//! The one argument is the value `pdf_parser` of the revision (0161).

fn main() {
    let parser = std::env::args().nth(1);
    let code = strata_extract::run(
        parser.as_deref(),
        &strata_extract::Paths::sandbox(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    );
    std::process::exit(code.code());
}
