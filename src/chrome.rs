// ============================================================
//  macondo — chrome
//  ChromeMode, chrome painting, UrlBar state/rendering.
// ============================================================
use crate::Text;
use crate::app::Focus;
use crate::paint::Canvas;
use crate::theme::{CHROME_BG, DIM_COLOR, ERROR_COLOR, FIELD_BG, FIELD_SELECTION, TEXT_COLOR};
pub const CHROME_H: usize = 50;

pub enum ChromeMode {
    Anchored, // bar visible, page reserves space for it
    Overlay,  // bar floats over the page
    Hidden,   // no bar
}

impl ChromeMode {
    pub fn page_top(&self) -> usize {
        match self {
            ChromeMode::Anchored => CHROME_H,
            _ => 0,
        }
    }
}

#[derive(Default)]
pub struct UrlBar {
    pub text: String,
    pub cursor: usize,
    pub focused: bool,
    pub selection: Option<(usize, usize)>, // i of the selection
}

impl UrlBar {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            focused: false,
            selection: None,
        } //wonder if none or 00 is mroe optimal one or the other
    }
    pub fn select(&mut self, anchor: usize, caret: usize) {
        self.selection = (anchor!=caret).then_some((anchor, caret));
    }
}

pub fn paint_chrome(
    canvas: &mut Canvas,
    mode: &ChromeMode,
    focus: &Focus,
    bar: &UrlBar,
    text: &Text,
) {
    if matches!(mode, ChromeMode::Hidden) {
        return;
    }
    canvas.fill_rect(0, 0, canvas.width, CHROME_H, CHROME_BG);
    let (fx, fy, fw, fh) = url_field_rect(canvas.width);
    canvas.fill_rect(fx as usize, fy as usize, fw as usize, fh as usize, FIELD_BG);
    let outline = if matches!(focus, Focus::UrlBar) {
        ERROR_COLOR
    } else {
        DIM_COLOR
    };
    canvas.rect_outline(fx as usize, fy as usize, fw as usize, fh as usize, outline);
    canvas.hline(0, CHROME_H - 1, canvas.width, DIM_COLOR);

    let baseline = fy + fh / 2 + 6;
    //draw here the selection part
    if let Some((anchor, caret)) = bar.selection {
        let start = anchor.min(caret) as usize;
        let end = anchor.max(caret) as usize;
        let text_x = (fx + 8) as usize;
        let left_x = text_x + text.measure(&bar.text[..start], 16.0);
        let right_x = text_x + text.measure(&bar.text[..end], 16.0);
    
        let right_x = right_x.min((fx + fw - 1) as usize);
        if left_x < right_x {
            canvas.fill_rect(left_x, (fy + 4) as usize, right_x - left_x, (fh - 8) as usize, FIELD_SELECTION);
        }      
    }
    text.draw_str(
        canvas,
        &bar.text,
        (fx + 8) as usize,
        baseline as usize,
        TEXT_COLOR,
        16.0,
    );

    if matches!(focus, Focus::UrlBar) {
        let cx = fx + 8 + text.measure(&bar.text[..bar.cursor], 16.0) as i32;
        canvas.vline(cx as usize, (fy + 4) as usize, (fh - 8) as usize, DIM_COLOR);
    }
}

pub fn url_field_rect(win_width: usize) -> (i32, i32, i32, i32) {
    // x, y, w, h — screen coords
    (8, 10, win_width as i32 - 16, CHROME_H as i32 - 20)
}

pub fn paint_url_selection(
    canvas: &mut Canvas,
    mode: &ChromeMode,
    focus: &Focus,
    bar: &UrlBar,
    text: &Text,
) {
    //some assumption are made, like if chrome
    //sighhh may need to repaint the bottom up
    let (fx, fy, fw, fh) = url_field_rect(canvas.width); //kinda sucks this type conv, if it happens enough->macro
    canvas.fill_rect(fx as usize, fy as usize, fw as usize, fh as usize, FIELD_SELECTION);
}
