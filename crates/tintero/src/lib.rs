use image::ImageFormat::Png;
use pdfium::{
    self, PdfiumBitmap, PdfiumBitmapFormat, PdfiumDocument, PdfiumRenderConfig, PdfiumResult,
};

pub struct Document {
    doc: PdfiumDocument,
}

impl Document {
    pub fn open(file: &str) -> PdfiumResult<Self> {
        Ok(Document {
            doc: PdfiumDocument::new_from_path(file, None)?,
        })
    }
    pub fn page_count(&self) -> usize {
        self.doc.page_count() as usize
    }

    pub fn render_to_file(&self, filename: &str, index: i32) -> PdfiumResult<()> {
        let page = self.doc.page(index)?;
        let config = PdfiumRenderConfig::new().with_height(1080);
        let bitmap: PdfiumBitmap = page.render(&config)?;
        println!(
            "width: {} height: {} format: {:?} byteslen: {} stride: {} first16: {:?}",
            bitmap.width(),
            bitmap.height(),
            bitmap.format(),
            bitmap.as_raw_bytes().len(),
            pdfium::lib().FPDFBitmap_GetStride(&bitmap),
            &bitmap.as_raw_bytes()[0..17]
        );
        bitmap.save(filename, Png)
    }
    pub fn render_page(&self, index: i32, height: i32) -> PdfiumResult<RenderedPage> {
        let page = self.doc.page(index)?;
        let config = PdfiumRenderConfig::new().with_height(height);
        let bitmap: PdfiumBitmap = page.render(&config)?;
        Ok(RenderedPage { page: bitmap })
    }
}
pub struct RenderedPage {
    page: PdfiumBitmap,
}

impl RenderedPage {
    pub fn width(&self) -> usize {
        self.page.width() as usize
    }
    pub fn height(&self) -> usize {
        self.page.height() as usize
    }
    pub fn stride(&self) -> usize {
        pdfium::lib().FPDFBitmap_GetStride(&self.page) as usize
    }
    pub fn format(&self) -> PdfiumBitmapFormat {
        //if i change to hayro i gotta change this!
        self.page.format()
    }
    pub fn pixels(&self) -> &[u8] {
        self.page.as_raw_bytes()
    }
    pub fn save_png(&self, filename: &str) ->PdfiumResult<()> {
        self.page.save(filename, Png)
    }
}
