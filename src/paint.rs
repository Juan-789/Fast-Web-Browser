// ============================================================
//  macondo — paint
//  Writes u32 ARGB pixels into a flat buffer. Turns a DisplayList
//  into pixels; owns nothing about layout or navigation.
// ============================================================
use crate::layout::DisplayList;
use crate::parse::dom::Dom;
use crate::parse::Diagnostic;
use crate::text::Text;
use crate::theme;

pub struct Canvas<'a> {
    pub buf: &'a mut [u32],
    pub width: usize,
    pub height: usize,
}

impl<'a> Canvas<'a> {
    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        let x_end = (x + w).min(self.width);
        let y_end = (y + h).min(self.height);
        for py in y..y_end {
            let row = py * self.width;
            self.buf[row + x .. row + x_end].fill(color);   // contiguous row fill
        }
    }

    pub fn hline(&mut self, x: usize, y: usize, w: usize, color: u32) {
        self.fill_rect(x, y, w, 1, color);
    }

    pub fn vline(&mut self, x: usize, y: usize, h: usize, color: u32) {
        self.fill_rect(x, y, 1, h, color);
    }

    pub fn rect_outline(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        self.hline(x, y, w, color);
        self.hline(x, y + h.saturating_sub(1), w, color);
        self.vline(x, y, h, color);
        self.vline(x + w.saturating_sub(1), y, h, color);
    }

    pub fn blend_px(&mut self, x: usize, y: usize, color: u32, alpha: u32) {
        if x >= self.width || y >= self.height { return; }
        let i = y * self.width + x;
        self.buf[i] = blend(self.buf[i], color, alpha);
    }
}

// Alpha blend: src over dst
fn blend(dst: u32, src_color: u32, alpha: u32) -> u32 {
    let r_s = (src_color >> 16) & 0xFF;
    let g_s = (src_color >>  8) & 0xFF;
    let b_s =  src_color        & 0xFF;
    let r_d = (dst >> 16) & 0xFF;
    let g_d = (dst >>  8) & 0xFF;
    let b_d =  dst        & 0xFF;

    let r = (r_s * alpha + r_d * (255 - alpha)) / 255;
    let g = (g_s * alpha + g_d * (255 - alpha)) / 255;
    let b = (b_s * alpha + b_d * (255 - alpha)) / 255;

    0xFF000000 | (r << 16) | (g << 8) | b
}

// Paint a laid-out page: clears the page area, draws every run in view,
// applying the current scroll offset. `viewport_y` is where the page
// starts below the chrome.
pub fn paint(dl: &DisplayList, canvas: &mut Canvas, text: &Text, scroll_y: i32, viewport_y: usize) {
    canvas.buf[canvas.width * viewport_y..].fill(theme::BG_COLOR);
    let viewport_y = viewport_y as i32;

    for run in &dl.runs {
        let y = viewport_y + run.y - scroll_y;
        if y < viewport_y - 32 { continue; }
        if y - run.font_size as i32 > canvas.height as i32 { break; } // runs are y-ordered
        if y < viewport_y || y >= canvas.height as i32 { continue; }

        text.draw_str(canvas, &run.text, run.x as usize, y as usize, run.color, run.font_size);
        if run.underline {
            text.underline(canvas, run.x as usize, y as usize, run.width as usize, run.color);
        }
    }
}

// Render diagnostic errors inline — your flagship feature
pub fn paint_diagnostics(diags: &[Diagnostic], y_start: usize, canvas: &mut Canvas, text: &Text) {
    if diags.is_empty() { return; }

    let mut y = y_start;
    let x = 40;

    canvas.fill_rect(x, y, canvas.width - x * 2, 2, theme::ERROR_COLOR);
    y += 8;
    text.draw_str(canvas, "Parse errors", x, y, theme::ERROR_COLOR, 16.0);
    y += 24;

    for diag in diags {
        text.draw_str(canvas, "●", x, y, theme::ERROR_COLOR, 16.0);
        text.draw_str(canvas, &diag.message, x + 16, y, theme::TEXT_COLOR, 16.0);
        y += 20;
        text.draw_str(canvas, &diag.hint, x + 16, y, theme::DIM_COLOR, 16.0);
        y += 28;
        if y > canvas.height { break; }
    }
}

// Render the RAM counter — always visible, day one
pub fn paint_debug_overlay(dom: &Dom, canvas: &mut Canvas, text: &Text) {
    let ram_kb = dom.ram_bytes() / 1024;
    let label  = format!("DOM: {} nodes  |  RAM: {} KB", dom.len(), ram_kb);
    let x      = canvas.width.saturating_sub(label.len() * 9 + 12);
    let y      = canvas.height.saturating_sub(20);
    text.draw_str(canvas, &label, x, y, theme::STATUS_COLOR, 16.0);
}
