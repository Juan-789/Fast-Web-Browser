// ============================================================
//  macondo — chrome
//  ChromeMode, chrome painting, UrlBar state/rendering.
// ============================================================
use crate::paint::Canvas;
use crate::theme::{ CHROME_BG, DIM_COLOR, ERROR_COLOR, FIELD_BG, TEXT_COLOR};
use crate::Text;
use crate::app::{Focus};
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

// pub fn paint_chrome(canvas: &mut Canvas, mode: &ChromeMode, focus: &Focus) {
//     if matches!(mode, ChromeMode::Hidden) { return; }
//     let (fx, fy, fw, fh) = url_field_rect(canvas.width);
//     canvas.fill_rect(fx as usize, fy as usize, fw as usize, fh as usize, FIELD_BG);
//     canvas.rect_outline(fx as usize, fy as usize, fw as usize, fh as usize, DIM_COLOR);
//     let outline = if matches!(focus, Focus::UrlBar) { ERROR_COLOR } else { DIM_COLOR };
 
//     canvas.fill_rect(0, 0, canvas.width, CHROME_H, CHROME_BG);
//     canvas.hline(0, CHROME_H - 1, canvas.width, DIM_COLOR);

//     canvas.rect_outline(8, 10, canvas.width - 16, CHROME_H - 20, DIM_COLOR);
// }

pub fn paint_chrome(canvas: &mut Canvas, mode: &ChromeMode, focus: &Focus, bar: &UrlBar, text: &Text) {
    if matches!(mode, ChromeMode::Hidden) { return; }
    canvas.fill_rect(0, 0, canvas.width, CHROME_H, CHROME_BG);
    let (fx, fy, fw, fh) = url_field_rect(canvas.width);
    canvas.fill_rect(fx as usize, fy as usize, fw as usize, fh as usize, FIELD_BG);
    let outline = if matches!(focus, Focus::UrlBar) { ERROR_COLOR } else { DIM_COLOR };
    canvas.rect_outline(fx as usize, fy as usize, fw as usize, fh as usize, outline);
    canvas.hline(0, CHROME_H - 1, canvas.width, DIM_COLOR);

    let baseline = fy + fh / 2 + 6;
    text.draw_str(canvas, &bar.text, (fx + 8) as usize, baseline as usize, TEXT_COLOR, 16.0);

    if matches!(focus, Focus::UrlBar) {
        let cx = fx + 8 + text.measure(&bar.text[..bar.cursor], 16.0) as i32;
        canvas.vline(cx as usize, (fy + 4) as usize, (fh - 8) as usize, DIM_COLOR);
    }
}


pub fn url_field_rect(win_width: usize) -> (i32, i32, i32, i32) {
    // x, y, w, h — screen coords
    (8, 10, win_width as i32 - 16, CHROME_H as i32 - 20)
}
