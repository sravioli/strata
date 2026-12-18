// The PDFBox parser of `robust` (tech design 0161). strata-extract runs it in the sandbox with the JRE.
// It reads the PDF on standard input and writes its text on standard output as UTF-8, with a form
// feed after each page. The other options of PDFTextStripper keep their defaults.
// Exit codes: 0 for the text, 11 when the PDF needs a password, 12 for each other error of PDFBox,
// 13 when the heap of -Xmx is full (the memory limit of the run, 0161).
// On an error it writes nothing to standard output. strata-extract maps each other result to a crash.
import java.io.IOException;
import java.io.OutputStream;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import org.apache.pdfbox.Loader;
import org.apache.pdfbox.pdmodel.PDDocument;
import org.apache.pdfbox.pdmodel.encryption.InvalidPasswordException;
import org.apache.pdfbox.text.PDFTextStripper;

public final class PdfboxText {
    static final int ENCRYPTED = 11;
    static final int MALFORMED = 12;
    static final int MEMORY = 13;

    public static void main(String[] args) throws IOException {
        byte[] data = System.in.readAllBytes();
        // The whole text first: an error after the first page writes no part of the text.
        StringWriter text = new StringWriter();
        try (PDDocument doc = Loader.loadPDF(data)) {
            PDFTextStripper stripper = new PDFTextStripper();
            stripper.setPageEnd("\f");
            stripper.writeText(doc, text);
        } catch (InvalidPasswordException e) {
            System.exit(ENCRYPTED);
        } catch (IOException | RuntimeException e) {
            System.exit(MALFORMED);
        } catch (OutOfMemoryError e) {
            System.exit(MEMORY);
        }
        OutputStream out = System.out;
        out.write(text.toString().getBytes(StandardCharsets.UTF_8));
        out.flush();
    }
}
