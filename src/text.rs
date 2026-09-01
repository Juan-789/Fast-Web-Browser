// ============================================================
//  macondo — fontdue wrapper
//  Rasterize, measure. Later: glyph cache.
// ============================================================
use crate::paint::Canvas;

pub struct Text {
    font: fontdue::Font,
}

impl Text {
    pub fn new() -> Self {
        // embedded font — no file I/O at runtime
        let font_data = include_bytes!("../assets/font.ttf");
        let font = fontdue::Font::from_bytes(
            font_data.as_ref(),
            fontdue::FontSettings::default(),
        ).expect("Failed to load embedded font");

        Self { font }
    }

    pub fn measure(&self, s: &str, size: f32) -> usize {
        self.measure_styled(s, size, false)
    }

    pub fn measure_styled(&self, s: &str, size: f32, bold: bool) -> usize {
        s.chars().map(|c| {
            let m: fontdue::Metrics = self.font.metrics(c, size);
            m.advance_width as usize + bold as usize
        }).sum()
    }

    pub fn draw_char(&self, canvas: &mut Canvas, c: char, x: usize, y: usize,
                      color: u32, size: f32) -> usize {
        let (metrics, bitmap) = self.font.rasterize(c, size);
        for row in 0..metrics.height {
            for col in 0..metrics.width {
                let alpha = bitmap[row * metrics.width + col] as u32;
                if alpha == 0 { continue; }
                let px = x as i32 + col as i32 + metrics.xmin;
                let py = y as i32 - metrics.height as i32 + row as i32 - metrics.ymin;
                if px < 0 || py < 0 { continue; }
                canvas.blend_px(px as usize, py as usize, color, alpha);
            }
        }
        metrics.advance_width as usize
    }

    pub fn draw_str(&self, canvas: &mut Canvas, s: &str, x: usize, y: usize,
                     color: u32, size: f32) -> usize {
        self.draw_str_styled(canvas, s, x, y, color, size, false, false)
    }

    // The embedded font has one face, so author font-weight/font-style use
    // small synthetic transforms until font-family selection exists.
    pub fn draw_str_styled(&self, canvas: &mut Canvas, s: &str, x: usize, y: usize,
                           color: u32, size: f32, bold: bool, italic: bool) -> usize {
        let mut cx = x;
        for c in s.chars() {
            let (metrics, bitmap) = self.font.rasterize(c, size);
            for row in 0..metrics.height {
                let shear = if italic { (metrics.height - row) / 5 } else { 0 };
                for col in 0..metrics.width {
                    let alpha = bitmap[row * metrics.width + col] as u32;
                    if alpha == 0 { continue; }
                    let px = cx as i32 + col as i32 + metrics.xmin + shear as i32;
                    let py = y as i32 - metrics.height as i32 + row as i32 - metrics.ymin;
                    if px < 0 || py < 0 { continue; }
                    canvas.blend_px(px as usize, py as usize, color, alpha);
                    if bold {
                        canvas.blend_px(px as usize + 1, py as usize, color, alpha);
                    }
                }
            }
            cx += metrics.advance_width as usize + bold as usize;
        }
        cx - x
    }

    pub fn underline(&self, canvas: &mut Canvas, x: usize, y: usize, w: usize, color: u32) {
        canvas.fill_rect(x, y + 2, w, 1, color);
    }
}
