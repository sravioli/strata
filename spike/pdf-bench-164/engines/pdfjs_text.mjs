// pdf.js as a command: the PDF on standard input, the text on standard output, a form feed after
// each page. Eval, scripting and font loading are off. Exit 1 on an error of the engine.
import { readFileSync } from "node:fs";
const PDFJS = process.env.PDFJS || "/pdfjs/node_modules/pdfjs-dist/legacy/build/pdf.mjs";
const pdfjs = await import(PDFJS);
try {
  const data = new Uint8Array(readFileSync(0));
  const doc = await pdfjs.getDocument({
    data, isEvalSupported: false, enableXfa: false, disableFontFace: true,
    useSystemFonts: false, stopAtErrors: false, verbosity: 0,
  }).promise;
  const out = [];
  for (let i = 1; i <= doc.numPages; i++) {
    const page = await doc.getPage(i);
    const tc = await page.getTextContent();
    out.push(tc.items.map((it) => it.str + (it.hasEOL ? "\n" : "")).join(""), "\f");
    page.cleanup();
  }
  process.stdout.write(out.join(""));
} catch (e) {
  process.stderr.write(`pdfjs error: ${e}\n`);
  process.exit(1);
}
