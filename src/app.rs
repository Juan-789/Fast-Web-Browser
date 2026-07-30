// ============================================================
//  macondo — App
//  Owns everything that survives across frames: the current page,
//  scroll position, url bar, chrome mode, and input focus.
// ============================================================
use crate::chrome::{ChromeMode, UrlBar};
use crate::parse::dom::Dom;
use crate::parse::Diagnostic;

pub enum Focus {
    Page,
    UrlBar,
}

pub struct App {
    pub url:         String,
    pub dom:         Dom,
    pub diags:       Vec<Diagnostic>,
    pub scroll_y:    i32,
    pub url_bar:     UrlBar,
    pub chrome_mode: ChromeMode,
    pub focus:       Focus,
}

impl App {
    pub fn new(url: String, dom: Dom, diags: Vec<Diagnostic>) -> Self {
        Self {
            url,
            dom,
            diags,
            scroll_y: 0,
            url_bar: UrlBar::new(),
            chrome_mode: ChromeMode::Anchored,
            focus: Focus::Page,
        }
    }

    // fetch -> parse the new url, replacing the current page on success
    pub fn navigate_to(&mut self, url: String) {
        if let Ok((dom, diags)) = crate::nav::navigate(&url) {
            self.dom = dom;
            self.diags = diags;
            self.url = url;
            self.scroll_y = 0;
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
