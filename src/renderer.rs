// ============================================================
//  macondo — renderer
//  Writes u32 ARGB pixels into a flat buffer.
//  No GPU. No compositor. One framebuffer.
// ============================================================

use crate::dom::{Dom, Tag};

pub const BG_COLOR: u32    = 0xFF1A1A1A; // dark background
pub const TEXT_COLOR: u32  = 0xFFE8E8E0; // off-white text
pub const ERROR_COLOR: u32 = 0xFFFF5555; // red for diagnostics
pub const DIM_COLOR: u32   = 0xFF888880; // muted
pub const LINK_COLOR: u32  = 0x3366CC; //blue
pub const RAM_COLOR: u32   = 0xFF44FF88; // green RAM counter
pub const GREEN: u32   = 0xFF44FF88; // green RAM counter

pub const  CHROME_H: usize = 50;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRect {
    pub x: u32, pub y: u32, pub height: u32, pub width: u32, pub href: String, pub z: Option<u32>, //layers are discrete
}
impl LinkRect {
    pub fn new() -> Self {
        Self { x: 0u32, y: 0u32, height: 0u32, width: 0u32, href: String::new(), z: None } // by default None
    }
}

pub struct Renderer {
    pub font:        fontdue::Font,
    pub font_size:   f32,
    pub line_height: f32,
}

impl Renderer {
    pub fn new() -> Self {
        // embedded font — no file I/O at runtime
        let font_data = include_bytes!("../assets/font.ttf");
        let font = fontdue::Font::from_bytes(
            font_data.as_ref(),
            fontdue::FontSettings::default(),
        ).expect("Failed to load embedded font");

        Self {
            font,
            font_size:   16.0,
            line_height: 22.0,
        }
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
        let mut cx = x;
        for c in s.chars() {
            cx += self.draw_char(canvas, c, cx, y, color, size);
        }
        cx - x
    }

    pub fn underline(&self, canvas: &mut Canvas, x: usize, y: usize, w: usize, color: u32) {
        canvas.fill_rect(x, y + 2, w, 1, color);
    }

    // Main render: walk the flat DOM, emit text to the pixel buffer
    pub fn render_dom(
        &mut self,
        dom:        &Dom,
        scroll_y:   i32,
        viewport_y: usize,
        canvas:        &mut Canvas,
    ) -> Vec<LinkRect> {
        // clear background
        canvas.buf[canvas.width*viewport_y..].fill(BG_COLOR);//how come this works? is the screen just a big vector? yes
        let viewport_y = viewport_y as i32; //why shadow?
        let margin_x = 40usize;
        let mut cursor_x = margin_x;
        let mut cursor_y = viewport_y + 20 - scroll_y;
        let mut link_rects: Vec<LinkRect> = vec!();


        // pre-order traversal is just a loop — your flat DOM at work
        'nodes: for node_id in dom.iter_preorder() {
            let tag = &dom.tags[node_id as usize];
            // block elements start a new line
            match tag {
                Tag::P | Tag::Div | Tag::H1 | Tag::H2 | Tag::H3 |
                Tag::Ul | Tag::Ol | Tag::Li | Tag::Body => {
                    if cursor_x > margin_x {
                        cursor_x = margin_x;
                        cursor_y += self.line_height as i32;
                    }
                }
                Tag::Br => {
                    cursor_x = margin_x;
                    cursor_y += self.line_height as i32;
                }
                _ => {
                    // println!("tag not identified");
                }
            }
            let font_size = match tag {
                        Tag::H1 => 28.0,
                        Tag::H2 => 22.0,
                        Tag::H3 => 18.0,
                        _       => 16.0,
            };
            let line_height = font_size*1.4;

            // render text spans — rich text, every node, no exceptions
            for span in dom.text_of(node_id) {
                let text = dom.text_bytes(span);
                let s = std::str::from_utf8(text).unwrap_or("?");

                let color = span.color.unwrap_or(if span.bold { TEXT_COLOR } else { DIM_COLOR });

                // skip if above or below viewport
                if cursor_y - font_size as i32> canvas.height as i32 { break 'nodes; }
                if cursor_y < viewport_y -32 {
                    // still need to advance cursor
                    for word in s.split_whitespace() {
                        let w = self.measure(word, font_size);
                        if cursor_x + w + 6 > canvas.width - margin_x {
                            cursor_x = margin_x;
                            cursor_y += self.line_height as i32;
                        }
                        cursor_x += w + 6;
                    }
                    continue;
                }

                // word-wrap
                let mut words =  s.split_whitespace().peekable();
                while let Some(word) = words.next() {
                    let w = self.measure(word, font_size);
                    let is_last = words.peek().is_none();
                    if cursor_x + w + 6 > canvas.width - margin_x && cursor_x > margin_x {
                        cursor_x = margin_x;
                        cursor_y += self.line_height as i32;
                    }
                    if cursor_y > viewport_y  && cursor_y < canvas.height as i32 {
                        self.draw_str(canvas, word, cursor_x, cursor_y as usize, color, font_size);
                        if span.underline {
                            let underline_space = if is_last {w} else {w+6};
                            self.underline(canvas, cursor_x, cursor_y as usize, underline_space, color);
                        }
                        if !span.link.is_empty(){
                            link_rects.push(LinkRect { x: cursor_x as u32, y: cursor_y as u32, height: self.line_height as u32, width: w as u32, href: span.link.to_owned(), z: None });
                        }
                    }
                    cursor_x += w + 6; // 6px word gap
                }
            }
        }
        // println!("{:?}", link_rects);
        link_rects
    }

    // Render diagnostic errors inline — your flagship feature
    pub fn render_diagnostics(
        &self,
        diags:     &[crate::parser::Diagnostic],
        y_start:   usize,
        canvas:       &mut Canvas,
    ) {
        if diags.is_empty() { return; }

        let mut y = y_start;
        let x = 40;

        // error panel header
        canvas.fill_rect(x, y, canvas.width - x *2, 2, ERROR_COLOR);
        y += 8;
        self.draw_str( canvas, "Parse errors", x, y, ERROR_COLOR, 16.0);
        y += 24;

        for diag in diags {
            self.draw_str(canvas, "●", x, y, ERROR_COLOR, 16.0);
            self.draw_str(canvas, &diag.message, x + 16, y, TEXT_COLOR, 16.0);
            y += 20;
            self.draw_str(canvas,&diag.hint, x + 16, y, DIM_COLOR, 16.0);
            y += 28;
            if y > canvas.height { break; }
        }
    }

    // Render the RAM counter — always visible, day one
    pub fn render_debug_overlay(
        &self,
        dom:        &Dom,
        canvas:        &mut Canvas,
    ) {
        let ram_kb = dom.ram_bytes() / 1024;
        let label  = format!("DOM: {} nodes  |  RAM: {} KB", dom.len(), ram_kb);
        let x      = canvas.width.saturating_sub(label.len() * 9 + 12);
        let y      = canvas.height.saturating_sub(20);
        self.draw_str(canvas, &label, x, y, RAM_COLOR, 16.0);
    }

    fn measure(&self, s: &str, size: f32) -> usize {
        s.chars().map(|c| {
            let m: fontdue::Metrics = self.font.metrics(c, size);
            m.advance_width as usize
        }).sum()
    }
    pub fn chrome_renderer(&self, canvas: &mut Canvas, mode: &ChromeMode) {
        if matches!(mode, ChromeMode::Hidden) {return; }
        canvas.fill_rect(0, 0, canvas.width, CHROME_H, GREEN);
        canvas.hline(0, CHROME_H - 1, canvas.width, DIM_COLOR);
        canvas.rect_outline(8, 10, canvas.width - 16, CHROME_H - 20, DIM_COLOR  );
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
pub enum ChromeMode {
    Anchored, //bar visible
    Overlay, //when it shows, when its between it and hidden
    Hidden, //no bar
}

impl ChromeMode {
    pub fn page_top(&self) -> usize {
        match self { ChromeMode::Anchored => CHROME_H, _ => 0}
    }
}

