// ============================================================
//  macondo — paint
//  Phase 4: LayoutTree -> DisplayList. Walks the box tree emitting
//  TextRuns — no geometry decisions here, only reading positions
//  build_layout_tree already computed. The f32 -> i32 rounding
//  happens once, right here, at the boundary into pixel space.
//
//  `rasterize` is the separate, later step that actually writes
//  u32 ARGB pixels from a DisplayList; it owns nothing about
//  layout or navigation and runs every frame (scroll included).
// ============================================================
use crate::layout::{BoxKind, LayoutTree};
use crate::parse::dom::Dom;
use crate::parse::Diagnostic;
use crate::style::ComputedStyle;
use crate::text::Text;
use crate::theme;

pub struct TextRun {
    pub x:         i32,
    pub y:         i32,     // document-space baseline
    pub text:      String,
    pub width:     i32,
    pub font_size: f32,
    pub color:     u32,
    pub bold:      bool,
    pub italic:    bool,
    pub underline: bool,
    pub link:      Option<String>,
}

pub struct DisplayList {
    pub viewport_background: u32,
    pub backgrounds: Vec<BackgroundRect>,
    pub runs: Vec<TextRun>,
}

pub struct BackgroundRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub color: u32,
}

// Walk the box tree and emit one TextRun per Word box. All geometry was
// already decided in phase 3 — this only reads it and resolves per-word
// style (color/underline/link) from the box's owning DOM node.
pub fn paint(tree: &LayoutTree, dom: &Dom, styles: &[ComputedStyle]) -> DisplayList {
    let viewport_background = canvas_background(dom, styles).unwrap_or(theme::PAGE_BG_COLOR);
    let mut backgrounds = Vec::new();
    let mut runs = Vec::new();

    for id in tree.iter_preorder() {
        let bx = &tree.boxes[id as usize];
        if matches!(bx.kind, BoxKind::Block | BoxKind::Inline) {
            if let Some(node) = bx.node_id {
                let color = styles[node as usize].reset.background_color;
                if color >> 24 != 0 && bx.width > 0.0 && bx.height > 0.0 {
                    backgrounds.push(BackgroundRect {
                        x: bx.x.round() as i32,
                        y: bx.y.round() as i32,
                        width: bx.width.round() as i32,
                        height: bx.height.round() as i32,
                        color,
                    });
                }
            }
        }
        if bx.kind != BoxKind::Word { continue; }

        let node = bx.node_id.expect("Word box must reference its owning text node");
        let computed = &styles[node as usize];
        let bytes = &dom.text_buf[bx.text_start as usize..(bx.text_start + bx.text_len) as usize];
        let text = std::str::from_utf8(bytes).unwrap_or("?").to_string();

        runs.push(TextRun {
            x: bx.x.round() as i32,
            y: bx.y.round() as i32,
            text,
            width: bx.width.round() as i32,
            font_size: computed.inherited.font_size,
            color: computed.inherited.color,
            bold: computed.inherited.bold,
            italic: computed.inherited.italic,
            underline: computed.inherited.underline,
            link: computed.link.clone(),
        });
    }

    DisplayList { viewport_background, backgrounds, runs }
}

// CSS paints the document canvas from the root background; when it is
// transparent, the body's background is propagated to that canvas. This is
// deliberately separate from block backgrounds, which only cover content.
fn canvas_background(dom: &Dom, styles: &[ComputedStyle]) -> Option<u32> {
    let background_for = |tag| {
        dom.iter_preorder()
            .find(|&node| dom.tags[node as usize] == tag)
            .map(|node| styles[node as usize].reset.background_color)
            .filter(|color| color >> 24 != 0)
    };
    background_for(crate::parse::dom::Tag::Html)
        .or_else(|| background_for(crate::parse::dom::Tag::Body))
}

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

// Rasterize a DisplayList: clears the page area, draws every run in view,
// applying the current scroll offset. `viewport_y` is where the page
// starts below the chrome. Runs every frame — scrolling never touches
// layout or paint, only this and the scroll_y it's given.
pub fn rasterize(dl: &DisplayList, canvas: &mut Canvas, text: &Text, scroll_y: i32, viewport_y: usize) {
    canvas.buf[canvas.width * viewport_y..].fill(dl.viewport_background);
    let viewport_y = viewport_y as i32;

    for background in &dl.backgrounds {
        let y = viewport_y + background.y - scroll_y;
        let bottom = y + background.height;
        if bottom <= viewport_y || y >= canvas.height as i32 { continue; }

        let visible_top = y.max(viewport_y);
        let visible_bottom = bottom.min(canvas.height as i32);
        if background.x < 0 || background.width <= 0 || visible_bottom <= visible_top { continue; }
        canvas.fill_rect(
            background.x as usize,
            visible_top as usize,
            background.width as usize,
            (visible_bottom - visible_top) as usize,
            background.color,
        );
    }

    for run in &dl.runs {
        let y = viewport_y + run.y - scroll_y;
        if y < viewport_y - 32 { continue; }
        if y - run.font_size as i32 > canvas.height as i32 { break; } // runs are y-ordered
        if y < viewport_y || y >= canvas.height as i32 { continue; }

        text.draw_str_styled(
            canvas,
            &run.text,
            run.x as usize,
            y as usize,
            run.color,
            run.font_size,
            run.bold,
            run.italic,
        );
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
