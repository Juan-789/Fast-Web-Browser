// ============================================================
//  macondo — App
//  Owns everything that survives across frames: the current page
//  (dom/styles/layout/display/scroll, via Page), the last viewport
//  width it laid out for, url bar, chrome mode, and input focus.
// ============================================================
use crate::chrome::{ChromeMode, UrlBar};
use crate::page::Page;
use crate::text::Text;

pub enum Focus {
    Page,
    UrlBar,
}

pub struct App {
    pub url:         String,
    pub page:        Page,
    pub last_width:  usize, // drives resize_if_needed's phases-3-4-only path
    pub url_bar:     UrlBar,
    pub chrome_mode: ChromeMode,
    pub focus:       Focus,
}

impl App {
    pub fn new(url: String, page: Page, viewport_w: usize) -> Self {
        Self {
            url,
            page,
            last_width: viewport_w,
            url_bar: UrlBar::new(),
            chrome_mode: ChromeMode::Anchored,
            focus: Focus::Page,
        }
    }

    // fetch -> Page::navigate (parse -> style -> layout -> paint) the new url
    pub fn navigate_to(&mut self, url: String, viewport_w: f32, text: &Text) {
        if let Ok(bytes) = crate::nav::fetch(&url) {
            self.page.navigate_with_url(&bytes, &url, viewport_w, text);
            self.url = url;
            self.last_width = viewport_w as usize;
        }
    }

    // Only re-runs layout+paint (Page::resize) when the width actually
    // changed — this is what keeps every other redraw (scroll included)
    // from re-laying out the page.
    pub fn resize_if_needed(&mut self, viewport_w: usize, text: &Text) {
        if viewport_w != self.last_width {
            self.last_width = viewport_w;
            self.page.resize(viewport_w as f32, text);
        }
    }

    pub fn focus_url_bar(&mut self) {
        self.focus = Focus::UrlBar;
        self.url_bar.text.clear();
        self.url_bar.cursor = 0;
    }
    pub fn blur(&mut self) { //leave focus
        self.focus = Focus::Page;
    }
}
