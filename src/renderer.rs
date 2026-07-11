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

    // Draw a single character, return advance width in pixels
    pub fn draw_char(
        &self,
        c:      char,
        x:      usize,
        y:      usize,
        color:  u32,
        buf:    &mut [u32],
        width:  usize,
        height: usize,
        size: f32,
    ) -> usize {
        let (metrics, bitmap) = self.font.rasterize(c, size); //should benchmark this vs loading it as a page
        let pen_y = y as i32 + metrics.ymin;

        for row in 0..metrics.height {
            for col in 0..metrics.width {
                let alpha = bitmap[row * metrics.width + col] as u32;
                if alpha == 0 { continue; }

                let px = x as i32 + col as i32 + metrics.xmin;
                let py = y as i32 - metrics.height as i32 + row as i32 - metrics.ymin;
                if px < 0 || py < 0 { continue; }
                let px = px as usize;
                let py = py as usize;
                if px >= width || py >= height { continue; }

                let idx = py * width + px;
                buf[idx] = blend(buf[idx], color, alpha);
            }
        }
        metrics.advance_width as usize
    }

    // Draw a string, returns x advance
    pub fn draw_str(
        &self,
        s:      &str,
        x:      usize,
        y:      usize,
        color:  u32,
        buf:    &mut [u32],
        width:  usize,
        height: usize,
        size: f32,
    ) -> usize {
        let mut cx = x;
        for c in s.chars() {
            cx += self.draw_char(c, cx, y, color, buf, width, height, size);
        }
        cx - x
    }

    // Draw a filled rectangle
    pub fn fill_rect(
        &self,
        x: usize, y: usize,
        w: usize, h: usize,
        color: u32,
        buf: &mut [u32],
        width: usize,
        height: usize,
    ) {
        for row in 0..h {
            let py = y + row;
            if py >= height { break; }
            for col in 0..w {
                let px = x + col;
                if px >= width { break; }
                buf[py * width + px] = color;
            }
        }
    }

    // Draw an underline under text
    pub fn underline(
        &self,
        x: usize, y: usize,
        w: usize,
        color: u32,
        buf: &mut [u32],
        width: usize,
        height: usize,
    ) {
        self.fill_rect(x, y + 2, w, 1, color, buf, width, height);
    }

    // Main render: walk the flat DOM, emit text to the pixel buffer
    pub fn render_dom(
        &mut self,
        dom:        &Dom,
        scroll_y:   i32,
        buf:        &mut [u32],
        win_width:  usize,
        win_height: usize,
    ) -> Vec<LinkRect> {
        // clear background
        buf[..win_width*50].fill(BG_COLOR);//how come this works? is the screen just a big vector? yes
        let viewport_y = 50 as i32;
        let margin_x = 40usize;
        let mut cursor_x = margin_x;
        let mut cursor_y = viewport_y + 20 - scroll_y;
        let mut link_rects: Vec<LinkRect> = vec!();
        let ink_top    = cursor_y - self.font_size as i32;      // approx ascent
        let ink_bottom = cursor_y + (self.font_size * 0.3) as i32; // approx descent

        // fully above the viewport → skip drawing (but keep advancing layout)
        if ink_bottom < viewport_y as i32 { /* measure-only path */ }

        // fully below the viewport → nothing further can be visible
        if ink_top > win_height as i32 { /* stop */ }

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
                let y = cursor_y as usize;

                // skip if above or below viewport
                if cursor_y - font_size as i32> win_height as i32 { break 'nodes; }
                if cursor_y < viewport_y -32 {
                    // still need to advance cursor
                    for word in s.split_whitespace() {
                        let w = self.measure(word, font_size);
                        if cursor_x + w + 6 > win_width - margin_x {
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
                    if cursor_x + w + 6 > win_width - margin_x && cursor_x > margin_x {
                        cursor_x = margin_x;
                        cursor_y += self.line_height as i32;
                    }
                    if cursor_y > viewport_y  && cursor_y < win_height as i32 {
                        self.draw_str(word, cursor_x, cursor_y as usize, color, buf, win_width, win_height, font_size);
                        if span.underline {
                            let underline_space = if is_last {w} else {w+6};
                            self.underline(cursor_x, y, underline_space, color, buf, win_width, win_height);   
                        }
                        if !span.link.is_empty(){
                            link_rects.push(LinkRect { x: cursor_x as u32, y: cursor_y as u32, height: win_height as u32, width: win_width as u32, href: span.link.to_owned(), z: None });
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
        buf:       &mut [u32],
        win_width: usize,
        win_height: usize,
    ) {
        if diags.is_empty() { return; }

        let mut y = y_start;
        let x = 40;

        // error panel header
        self.fill_rect(x, y, win_width - x * 2, 2, ERROR_COLOR, buf, win_width, win_height);
        y += 8;
        self.draw_str("Parse errors", x, y, ERROR_COLOR, buf, win_width, win_height, 16.0);
        y += 24;

        for diag in diags {
            self.draw_str("●", x, y, ERROR_COLOR, buf, win_width, win_height, 16.0);
            self.draw_str(&diag.message, x + 16, y, TEXT_COLOR, buf, win_width, win_height, 16.0);
            y += 20;
            self.draw_str(&diag.hint, x + 16, y, DIM_COLOR, buf, win_width, win_height, 16.0);
            y += 28;
            if y > win_height { break; }
        }
    }

    // Render the RAM counter — always visible, day one
    pub fn render_debug_overlay(
        &self,
        dom:        &Dom,
        buf:        &mut [u32],
        win_width:  usize,
        win_height: usize,
    ) {
        let ram_kb = dom.ram_bytes() / 1024;
        let label  = format!("DOM: {} nodes  |  RAM: {} KB", dom.len(), ram_kb);
        let x      = win_width.saturating_sub(label.len() * 9 + 12);
        let y      = win_height.saturating_sub(20);
        self.draw_str(&label, x, y, RAM_COLOR, buf, win_width, win_height, 16.0);
    }

    fn measure(&self, s: &str, size: f32) -> usize {
        s.chars().map(|c| {
            let m: fontdue::Metrics = self.font.metrics(c, size);
            m.advance_width as usize
        }).sum()
    }
    pub fn chrome_renderer(
        &self,
        buf: &mut [u32],
        win_width:  usize,
        win_height: usize,
        //height should be default 
        mode: ChromeMode,
    ) {
        //make a simple box
        self.fill_rect(0, 0, 30, 30, GREEN, buf, win_width, win_height);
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



