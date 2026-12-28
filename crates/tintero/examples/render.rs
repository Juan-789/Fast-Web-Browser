use pdfium::PdfiumResult;
use tintero::Document;

fn render_pdf(filename: &str) -> PdfiumResult<()> {
    let document = Document::open(filename)?;
    let output = format!("{filename}.png");

    document.render_to_file(&output, 0)
}

fn main() -> PdfiumResult<()> {
    let filename = std::env::args().nth(1).expect("Expected a PDF filename");

    render_pdf(&filename)
}
