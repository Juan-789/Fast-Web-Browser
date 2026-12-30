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
use crate::parse::{self, dom::{Dom, Tag}, Diagnostic};
use crate::style::{self, ComputedStyle};
use crate::text::Text;
use crate::css::AuthorStyleSet;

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
            display:  DisplayList {
                viewport_background: crate::theme::PAGE_BG_COLOR,
                backgrounds: Vec::new(),
                runs: Vec::new(),
            },
            scroll_y: 0,
            #[cfg(debug_assertions)]
            layout_calls: 0,
        }
    }

    // Phases 1-4: parse -> style -> layout -> paint.
    pub fn navigate(&mut self, bytes: &[u8], viewport_w: f32, text: &Text) {
        self.navigate_with_author(bytes, viewport_w, text, |dom| AuthorStyleSet::from_dom(dom));
    }

    // URL-aware navigation additionally fetches author stylesheets linked by
    // the document. Fetch failures intentionally leave that sheet absent and
    // do not prevent the HTML document itself from rendering.
    pub fn navigate_with_url(&mut self, bytes: &[u8], document_url: &str, viewport_w: f32, text: &Text) {
        self.navigate_with_author(bytes, viewport_w, text, |dom| {
            author_styles_for_document(dom, document_url, |url| crate::nav::fetch(url).ok())
        });
    }

    fn navigate_with_author(
        &mut self,
        bytes: &[u8],
        viewport_w: f32,
        text: &Text,
        make_author: impl FnOnce(&Dom) -> AuthorStyleSet,
    ) {
        let (dom, diags) = parse::parse(bytes);
        let author = make_author(&dom);
        self.dom = dom;
        self.diags = diags;
        self.styles = style::resolve_styles_with_author(&self.dom, &author);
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
    pub fn set_scroll(&mut self, y: i32, viewport_height: usize) {
        let document_bottom = self.layout.boxes.first()
            .map_or(0.0, |root| root.y + root.height);
        let max_scroll = (document_bottom.ceil() as i32)
            .saturating_sub(viewport_height.min(i32::MAX as usize) as i32)
            .max(0);
        self.scroll_y = y.clamp(0, max_scroll);
    }

    // JSON Lines dump of the current layout, for diffing against a
    // browser's resolved geometry. Needs layout + styles, so it hangs off
    // Page (post-navigate), not the navigation path itself.
    pub fn dump(&self) -> String {
        self.layout.dump(&self.dom, &self.styles)
    }
}

fn author_styles_for_document(
    dom: &Dom,
    document_url: &str,
    mut fetch: impl FnMut(&str) -> Option<Vec<u8>>,
) -> AuthorStyleSet {
    let mut sources: Vec<Vec<u8>> = Vec::new();
    for node in dom.iter_preorder() {
        match dom.tags[node as usize] {
            Tag::Style => {
                if let Some(bytes) = dom.children_of(node).find_map(|child| {
                    (dom.tags[child as usize] == Tag::Text)
                        .then(|| dom.text_data_of(child).map(|text| dom.text_bytes(text)))
                        .flatten()
                }) {
                    sources.push(bytes.to_vec());
                } else {
                    sources.push(Vec::new());
                }
            }
            Tag::Link if is_stylesheet_link(dom, node) => {
                let Some(href) = dom.attr(node, b"href") else { continue; };
                let Ok(href) = std::str::from_utf8(href) else { continue; };
                let url = crate::nav::resolve_relative_url(document_url, href);
                if let Some(bytes) = fetch(&url) {
                    sources.push(bytes);
                }
            }
            _ => {}
        }
    }
    AuthorStyleSet::from_sources(sources.iter().map(Vec::as_slice))
}

fn is_stylesheet_link(dom: &Dom, node: u32) -> bool {
    dom.attr(node, b"rel")
        .is_some_and(|rel| {
            rel.split(u8::is_ascii_whitespace)
                .any(|token| token.eq_ignore_ascii_case(b"stylesheet"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_flow_collapses_spaces_across_inline_tags() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<p> \thello    <span></span>\r\n world! </p><p>hel<b>lo</b> <i>world</i>!</p>",
            600.0, &text);
        let runs = &page.display.runs;
        assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
            ["hello", "world!", "hel", "lo", "world", "!"]);
        let space = text.measure(" ", runs[0].font_size) as i32;
        assert_eq!(runs[0].x, runs[2].x);
        assert_eq!(runs[1].x, runs[0].x + runs[0].width + space);
        assert_eq!(runs[3].x, runs[2].x + runs[2].width);
        assert_eq!(runs[4].x, runs[3].x + runs[3].width + space);
        assert_eq!(runs[5].x, runs[4].x + runs[4].width);
    }

    #[test]
    fn wrapping_moves_the_entire_styled_word_and_discards_the_space() {
        let text = Text::new();
        let mut page = Page::new();
        let html = b"<p>say hel<b>lo</b></p>";
        page.navigate(html, 600.0, &text);
        let wide = &page.display.runs;
        // Allow exactly enough room for "say hel" on the first line.
        let width = wide[1].x + wide[1].width - wide[0].x;
        page.resize((width + 80) as f32, &text); // 40px page gutters
        let runs = &page.display.runs;
        assert!(runs[1].y > runs[0].y);
        assert_eq!(runs[1].x, runs[0].x);
        assert_eq!(runs[2].y, runs[1].y);
        assert_eq!(runs[2].x, runs[1].x + runs[1].width);
    }

    #[test]
    fn startup_fixture_loads_its_stylesheet_and_renders() {
        let url = crate::nav::rendering_example_url();
        let html = crate::nav::fetch(&url).unwrap();
        let text = Text::new();
        let mut page = Page::new();
        page.navigate_with_url(&html, &url, 360.0, &text);
        assert!(page.display.runs.iter().any(|run| run.text == "Linked" && run.color == 0xff0000ff));
        let href = page.display.runs.iter().find_map(|run| run.link.as_ref()).unwrap();
        assert!(crate::nav::fetch(&crate::nav::resolve_relative_url(&url, href)).is_ok());
        let mut pixels = vec![0; 360 * 640];
        let mut canvas = paint::Canvas { buf: &mut pixels, width: 360, height: 640 };
        paint::rasterize(&page.display, &mut canvas, &text, 0, 0);
        page.set_scroll(i32::MAX, 640);
        assert!(page.scroll_y > 0);
        paint::rasterize(&page.display, &mut canvas, &text, page.scroll_y, 0);
    }

    #[test]
    fn scrolling_never_triggers_a_layout_pass() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<html><body><p>hello world</p></body></html>", 800.0, &text);

        let calls_after_navigate = page.layout_calls;
        assert_eq!(calls_after_navigate, 1);

        for y in [40, 80, 0, 400] {
            page.set_scroll(y, 0);
        }

        assert_eq!(page.layout_calls, calls_after_navigate, "scrolling must not re-run layout");
        assert_eq!(page.scroll_y, (page.layout.boxes[0].y + page.layout.boxes[0].height).ceil() as i32);
    }

    #[test]
    fn scrolling_stops_at_document_edges_and_adjusts_to_viewport() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<p>one</p><p>two</p><p>three</p>", 400.0, &text);
        let bottom = (page.layout.boxes[0].y + page.layout.boxes[0].height).ceil() as i32;

        page.set_scroll(i32::MAX, 20);
        assert_eq!(page.scroll_y, (bottom - 20).max(0));
        page.set_scroll(-1, 20);
        assert_eq!(page.scroll_y, 0);
        page.set_scroll(i32::MAX, bottom as usize + 100);
        assert_eq!(page.scroll_y, 0);
        page.set_scroll(i32::MAX, 20);
        page.set_scroll(page.scroll_y, bottom as usize);
        assert_eq!(page.scroll_y, 0);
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

    #[test]
    fn embedded_author_css_reaches_computed_styles_layout_and_paint() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(
            br#"<style>
                p { color: red; font-size: 24px; font-weight: bold; font-style: italic;
                    text-decoration-line: underline; line-height: 2; margin-top: 10px; margin-bottom: 12px }
                .hidden { display: none }
                #second { color: blue !important }
            </style>
            <p>styled words</p><p id="second">second</p><p class="hidden">gone</p>"#,
            800.0,
            &text,
        );

        let paragraphs: Vec<u32> = page
            .dom
            .iter_preorder()
            .filter(|&node| page.dom.tags[node as usize] == crate::parse::dom::Tag::P)
            .collect();
        assert_eq!(paragraphs.len(), 3);

        let styled = &page.styles[paragraphs[0] as usize];
        assert_eq!(styled.inherited.color, 0xFFFF0000);
        assert_eq!(styled.inherited.font_size, 24.0);
        assert_eq!(styled.inherited.line_height, 48.0);
        assert!(styled.inherited.bold && styled.inherited.italic && styled.inherited.underline);
        assert_eq!(styled.reset.margin_top, 10.0);
        assert_eq!(styled.reset.margin_bottom, 12.0);
        assert_eq!(page.styles[paragraphs[2] as usize].reset.display, crate::style::Display::None);

        let styled_runs: Vec<_> = page.display.runs.iter().filter(|run| run.text == "styled" || run.text == "words").collect();
        assert_eq!(styled_runs.len(), 2);
        assert!(styled_runs.iter().all(|run| {
            run.color == 0xFFFF0000
                && run.font_size == 24.0
                && run.bold
                && run.italic
                && run.underline
        }));
        assert!(page.display.runs.iter().any(|run| run.text == "second" && run.color == 0xFF0000FF));
        assert!(!page.display.runs.iter().any(|run| run.text == "gone"));
    }

    #[test]
    fn author_background_and_horizontal_margins_change_geometry_and_pixels() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(
            br#"<style>
                .card { background-color: #123456; margin-top: 0; margin-bottom: 0; }
                .card { margin-left: 30px; margin-right: 50px; }
            </style><p class="card">card</p>"#,
            800.0,
            &text,
        );

        let paragraph = page
            .dom
            .iter_preorder()
            .find(|&node| page.dom.tags[node as usize] == crate::parse::dom::Tag::P)
            .unwrap();
        let block = page
            .layout
            .boxes
            .iter()
            .find(|box_| box_.node_id == Some(paragraph) && box_.kind == crate::layout::BoxKind::Block)
            .unwrap();
        assert_eq!(block.x, 70.0);
        assert_eq!(block.width, 640.0);
        assert!(block.height >= page.styles[paragraph as usize].inherited.line_height);

        let background = page.display.backgrounds.iter().find(|rect| rect.color == 0xFF123456).unwrap();
        assert_eq!(background.x, 70);
        assert_eq!(background.width, 640);
        assert!(background.height > 0);
        let run = page.display.runs.iter().find(|run| run.text == "card").unwrap();
        assert!(run.y >= background.y && run.y <= background.y + background.height);

        let mut pixels = vec![0; 800 * 120];
        let mut canvas = crate::paint::Canvas { buf: &mut pixels, width: 800, height: 120 };
        crate::paint::rasterize(&page.display, &mut canvas, &text, 0, 0);
        assert_eq!(pixels[(background.y as usize + 1) * 800 + 700], 0xFF123456);
    }

    #[test]
    fn body_background_propagates_to_the_whole_viewport() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(
            b"<html><head><style>body { background-color: #254b70 }</style></head><body><p>short</p></body></html>",
            400.0,
            &text,
        );
        assert_eq!(page.display.viewport_background, 0xFF254B70);

        let mut pixels = vec![0; 400 * 300];
        let mut canvas = crate::paint::Canvas { buf: &mut pixels, width: 400, height: 300 };
        crate::paint::rasterize(&page.display, &mut canvas, &text, 0, 0);
        assert_eq!(pixels[250 * 400 + 200], 0xFF254B70, "pixel is below all document content");
    }

    #[test]
    fn unstyled_documents_use_chrome_like_canvas_and_text_colors() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(b"<p><a href='/next'>link</a></p>", 400.0, &text);
        assert_eq!(page.display.viewport_background, crate::theme::PAGE_BG_COLOR);
        assert_eq!(page.display.runs[0].color, crate::theme::PAGE_LINK_COLOR);
    }

    #[test]
    fn linked_stylesheets_are_fetched_resolved_and_cascaded_in_document_order() {
        let (dom, diagnostics) = parse::parse(
            b"<link rel='stylesheet preload' href='/css/base.css'><style>p { color: blue }</style><p>styled</p>",
        );
        assert!(diagnostics.is_empty());
        let mut requested = Vec::new();
        let author = author_styles_for_document(&dom, "https://example.com/posts/one", |url| {
            requested.push(url.to_owned());
            Some(b"p { color: red; font-size: 22px }".to_vec())
        });
        let styles = style::resolve_styles_with_author(&dom, &author);
        let paragraph = dom
            .iter_preorder()
            .find(|&node| dom.tags[node as usize] == crate::parse::dom::Tag::P)
            .unwrap();

        assert_eq!(requested, vec!["https://example.com/css/base.css"]);
        assert_eq!(styles[paragraph as usize].inherited.color, 0xFF0000FF);
        assert_eq!(styles[paragraph as usize].inherited.font_size, 22.0);
    }

    #[test]
    fn max_width_auto_margins_padding_and_text_align_build_a_centered_content_column() {
        let text = Text::new();
        let mut page = Page::new();
        page.navigate(
            b"<html><head><style>body { max-width: 100px; margin: auto; padding: 10px; text-align: center }</style></head><body><p>centered</p></body></html>",
            400.0,
            &text,
        );
        let body = page
            .dom
            .iter_preorder()
            .find(|&node| page.dom.tags[node as usize] == crate::parse::dom::Tag::Body)
            .unwrap();
        let body_box = page
            .layout
            .boxes
            .iter()
            .find(|box_| box_.node_id == Some(body) && box_.kind == crate::layout::BoxKind::Block)
            .unwrap();

        // Root content width is 320px (400px viewport minus its two 40px
        // gutters). Body has 100px content + 20px padding and centered auto
        // margins, hence its 140px border-box start.
        assert_eq!(body_box.x, 140.0);
        assert_eq!(body_box.width, 120.0);
        assert!(page.display.runs.iter().find(|run| run.text == "centered").unwrap().x > 150);
    }
}
