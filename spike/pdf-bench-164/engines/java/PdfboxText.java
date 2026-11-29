// PDFBox as a command: the PDF on standard input, the text on standard output, a form feed after
// each page. Exit 1 on an error of the engine.
import java.io.*;
import java.nio.charset.StandardCharsets;
import org.apache.pdfbox.Loader;
import org.apache.pdfbox.pdmodel.PDDocument;
import org.apache.pdfbox.text.PDFTextStripper;

public class PdfboxText {
    public static void main(String[] args) throws IOException {
        byte[] data = System.in.readAllBytes();
        try (PDDocument doc = Loader.loadPDF(data)) {
            PDFTextStripper s = new PDFTextStripper();
            s.setSortByPosition(false);
            s.setPageEnd("\f");
            Writer w = new BufferedWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8));
            s.writeText(doc, w);
            w.flush();
        } catch (Exception e) {
            System.err.println("pdfbox error: " + e);
            System.exit(1);
        }
    }
}
