// The formats that the API extracts (designs 0007, 0102 and 0161), and the plain text of each
// failure class. The API decides the format from the bytes: the content type here is what the
// site declares, and the API uses it only as the CSV hint.

/** The content type of each extension that the site accepts. */
export const TYPES: Record<string, string> = {
  ".pdf": "application/pdf",
  ".docx": "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
  ".pptx": "application/vnd.openxmlformats-officedocument.presentationml.presentation",
  ".xlsx": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
  ".csv": "text/csv",
};

/** The value of the `accept` attribute of a file input. */
export const ACCEPT = [...Object.keys(TYPES), ...new Set(Object.values(TYPES))].join(",");

function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot < 0 ? "" : name.slice(dot).toLowerCase();
}

/** The content type of a file: the type that the browser gives, or else the type of its extension. */
export function contentType(file: File): string {
  return file.type || TYPES[extension(file.name)] || "application/octet-stream";
}

export function isPdf(file: File): boolean {
  return contentType(file) === TYPES[".pdf"];
}

/** The values of `pdf_parser` (design 0161), with what each one gives. The first is the default. */
export const PDF_PARSERS: [string, string][] = [
  ["accurate", "accurate (the best text)"],
  ["fast", "fast (the shortest time)"],
  ["robust", "robust (the most text from a damaged file)"],
];

/** The plain text of each failure class of 0007 and 0161. */
const CLASSES: Record<string, string> = {
  FileTooLarge: "The file is larger than 100 MB.",
  ExtractionTimeout: "The extraction took too long.",
  ExtractionMemory: "The extraction used too much memory.",
  ExtractionCrash: "The parser stopped with an error.",
  ExtractionOutputTooLarge: "The file has more than 50 MB of text.",
  ArchiveTooLarge: "The file expands to more than 500 MB.",
  UnsupportedFormat: "Strata cannot read this format.",
  EncryptedFile: "The file needs a password.",
  MalformedFile: "The file is damaged.",
  InvalidOutput: "The parser gave output that Strata could not check.",
  ParserNotEnabled: "This deployment does not enable the PDF parser of the upload.",
};

/** The plain text and the name of a class, or the name only for a class that the site does not know. */
export function failure(errorClass: string): string {
  const text = CLASSES[errorClass];
  return text ? `${text} (${errorClass})` : errorClass;
}
