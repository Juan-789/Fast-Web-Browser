// ============================================================
//  macondo — chrome
//  ChromeMode, chrome painting, UrlBar state/rendering.
// ============================================================
use crate::paint::Canvas;
use crate::theme;

pub const CHROME_H: usize = 50;

pub enum ChromeMode {
    Anchored, // bar visible, page reserves space for it
    Overlay,  // bar floats over the page
    Hidden,   // no bar
}

impl ChromeMode {
    pub fn page_top(&self) -> usize {
        match self { ChromeMode::Anchored => CHROME_H, _ => 0 }
    }
}

pub struct UrlBar {
    pub text:    String,
    pub cursor:  usize,
    pub focused: bool,
}

impl UrlBar {
    pub fn new() -> Self {
        Self { text: String::new(), cursor: 0, focused: false }
    }
}

pub fn paint_chrome(canvas: &mut Canvas, mode: &ChromeMode) {
    if matches!(mode, ChromeMode::Hidden) { return; }
    canvas.fill_rect(0, 0, canvas.width, CHROME_H, theme::CHROME_BG);
    canvas.hline(0, CHROME_H - 1, canvas.width, theme::DIM_COLOR);
    canvas.rect_outline(8, 10, canvas.width - 16, CHROME_H - 20, theme::DIM_COLOR);
}
