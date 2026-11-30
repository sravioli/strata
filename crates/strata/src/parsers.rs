//! The PDF parsers of tech design 0161: the value `pdf_parser` of a revision, and the list of the
//! enabled values in `STRATA_PDF_PARSERS`, for `strata api` and `strata worker`.

/// The setting of the enabled values.
pub const PARSERS_VAR: &str = "STRATA_PDF_PARSERS";

/// The value of `STRATA_PDF_PARSERS` when the variable is absent.
pub const DEFAULT: &str = "accurate,robust";

/// The value `pdf_parser`. Each value names what the tenant gets, not the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfParser {
    /// MuPDF (`mutool`).
    Accurate,
    /// PDFium.
    Fast,
    /// Apache PDFBox.
    Robust,
}

impl PdfParser {
    pub const ALL: [PdfParser; 3] = [Self::Accurate, Self::Fast, Self::Robust];

    /// The text of the value, as in the API and in the column `revisions.pdf_parser`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accurate => "accurate",
            Self::Fast => "fast",
            Self::Robust => "robust",
        }
    }

    /// The value of an exact text, or `None`.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
}

/// The enabled values of `STRATA_PDF_PARSERS`, separated by commas. An absent variable gives
/// `DEFAULT`. An empty list, an empty item or an item that is not one of the three values is an
/// error that names the variable.
pub fn enabled(value: Option<&str>) -> Result<Vec<PdfParser>, String> {
    let value = value.unwrap_or(DEFAULT);
    let mut list = Vec::new();
    for item in value.split(',').map(str::trim) {
        let p = PdfParser::parse(item).ok_or_else(|| {
            format!("{PARSERS_VAR}: {item:?} is not one of accurate, fast and robust")
        })?;
        if !list.contains(&p) {
            list.push(p);
        }
    }
    Ok(list)
}

/// `enabled` of the variable of the environment of the process.
pub fn from_env() -> Result<Vec<PdfParser>, String> {
    enabled(std::env::var(PARSERS_VAR).ok().as_deref())
}

#[cfg(test)]
mod tests {
    use super::PdfParser::*;
    use super::*;

    #[test]
    fn no_variable_gives_accurate_and_robust() {
        assert_eq!(enabled(None), Ok(vec![Accurate, Robust]));
    }

    #[test]
    fn a_list_gives_its_values_once_in_order() {
        assert_eq!(
            enabled(Some("robust, fast,accurate,fast")),
            Ok(vec![Robust, Fast, Accurate])
        );
        assert_eq!(enabled(Some("accurate")), Ok(vec![Accurate]));
    }

    #[test]
    fn a_list_that_is_not_valid_names_the_variable() {
        for bad in [
            "",
            " ",
            "accurate,mupdf",
            "accurate,",
            ",robust",
            "Accurate",
        ] {
            let e = enabled(Some(bad)).unwrap_err();
            assert!(e.starts_with(PARSERS_VAR), "{bad:?}: {e}");
        }
    }

    #[test]
    fn each_value_reads_back() {
        for p in PdfParser::ALL {
            assert_eq!(PdfParser::parse(p.as_str()), Some(p));
        }
        assert_eq!(PdfParser::parse("mupdf"), None);
    }
}
