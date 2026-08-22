// ============================================================
//  macondo — page
//  Owns the pipeline output: parsed Dom, resolved styles, the
//  layout box tree, and the paint-ready DisplayList.
//
//  navigate() runs all four phases (parse -> style -> layout ->
//  paint). resize() re-runs only layout + paint (phases 3-4) —
//  the Dom and styles don't depend on viewport width. Scrolling
//  never calls either: set_scroll only ever touches scroll_y.
// ============================================================
use crate::layout::{self, LayoutTree};
use crate::paint::{self, DisplayList};
use crate::parse::{self, dom::Dom, Diagnostic};
use crate::style::{self, ComputedStyle};
use crate::text::Text;

pub struct Page {
    pub dom:      Dom,
    pub diags:    Vec<Diagnostic>,
    pub styles:   Vec<ComputedStyle>,
    pub layout:   LayoutTree,
    pub display:  DisplayList,
    pub scroll_y: i32,

    // M1 milestone, made testable: this only increments inside relayout,
    // which navigate/resize call and set_scroll never does.
    #[cfg(debug_assertions)]
    pub layout_calls: u32,
}

impl Page {
    pub fn new() -> Self {
        Self {
            dom:      Dom::new(),
            diags:    Vec::new(),
            styles:   Vec::new(),
            layout:   LayoutTree { boxes: Vec::new() },
            display:  DisplayList { runs: Vec::new() },
            scroll_y: 0,
            #[cfg(debug_assertions)]
            layout_calls: 0,
        }
    }

    // Phases 1-4: parse -> style -> layout -> paint.
    pub fn navigate(&mut self, bytes: &[u8], viewport_w: f32, text: &Text) {
        let (dom, diags) = parse::parse(bytes);
        self.dom = dom;
        self.diags = diags;
        self.styles = style::resolve_styles(&self.dom);
        self.relayout(viewport_w, text);
        self.scroll_y = 0;
    }

    // Phases 3-4 only — Dom/styles are viewport-independent.
    pub fn resize(&mut self, viewport_w: f32, text: &Text) {
        self.relayout(viewport_w, text);
    }

    fn relayout(&mut self, viewport_w: f32, text: &Text) {
        self.layout = layout::build_layout_tree(&self.dom, &self.styles, viewport_w, text);
        self.display = paint::paint(&self.layout, &self.dom, &self.styles);
        #[cfg(debug_assertions)]
        { self.layout_calls += 1; }
    }

    // The only thing scrolling is allowed to touch.
    pub fn set_scroll(&mut self, y: i32) {
        self.scroll_y = y.max(0);
    }

    // JSON Lines dump of the current layout, for diffing against a
    // browser's resolved geometry. Needs layout + styles, so it hangs off
    // Page (post-navigate), not the navigation path itself.
    pub fn dump(&self) -> String {
        self.layout.dump(&self.dom, &self.styles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_never_triggers_a_layout_pass() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<html><body><p>hello world</p></body></html>", 800.0, &text);

        let calls_after_navigate = page.layout_calls;
        assert_eq!(calls_after_navigate, 1);

        for y in [40, 80, 0, 400] {
            page.set_scroll(y);
        }

        assert_eq!(page.layout_calls, calls_after_navigate, "scrolling must not re-run layout");
        assert_eq!(page.scroll_y, 400);
    }

    #[test]
    fn resize_relayouts_without_reparsing() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<html><body><p>hello world</p></body></html>", 800.0, &text);
        let node_count_before = page.dom.len();

        page.resize(400.0, &text);

        assert_eq!(page.layout_calls, 2, "resize must run exactly one more layout pass");
        assert_eq!(page.dom.len(), node_count_before, "resize must not reparse the Dom");
    }
}
