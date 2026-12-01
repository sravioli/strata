//! `strata-extract`: one file on standard input, one JSON document on standard output (0007).
//! The arguments are the value `pdf_parser` of the revision (0161) and the optional CSV hint
//! `csv` (design 0102).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let code = strata_extract::run(
        &args,
        &strata_extract::Paths::sandbox(),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    );
    std::process::exit(code.code());
}
