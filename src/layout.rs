// ============================================================
//  macondo — layout
//  Phase 3 only: Dom + ComputedStyle -> LayoutTree, a real box
//  tree in f32 document space. No scroll, no viewport offset, no
//  pixels, no TextRuns — paint.rs walks this tree to build those.
// ============================================================
use crate::parse::dom::{Dom, Tag, NULL};
use crate::style::{ComputedStyle, Display, Inherited, TextAlign};
use crate::text::Text;

const MARGIN_X:  f32 = 40.0;
const TOP_MARGIN: f32 = 20.0;

fn collapsible_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxKind {
    Block,
    Inline,
    Anonymous, // wraps a run of inline-level children in a mixed block container
    Word,      // one measured, positioned word — the only kind paint reads text from
}

pub struct LayoutBox {
    pub node_id:      Option<u32>, // owning DOM node; None for Anonymous boxes
    pub kind:         BoxKind,
    pub parent:       u32,
    pub first_child:  u32,
    pub next_sibling: u32,
    pub x:      f32,
    pub y:      f32,
    pub width:  f32,
    pub height: f32,
    pub text_start: u32, // BoxKind::Word only — slice into Dom::text_buf
    pub text_len:   u32,
}

pub struct LayoutTree {
    pub boxes: Vec<LayoutBox>,
}

impl LayoutTree {
    fn push_box(&mut self, parent: u32, kind: BoxKind, node_id: Option<u32>) -> u32 {
        let id = self.boxes.len() as u32;
        self.boxes.push(LayoutBox {
            node_id, kind, parent,
            first_child: NULL, next_sibling: NULL,
            x: 0.0, y: 0.0, width: 0.0, height: 0.0,
            text_start: 0, text_len: 0,
        });
        if parent != NULL {
            let p = parent as usize;
            if self.boxes[p].first_child == NULL {
                self.boxes[p].first_child = id;
            } else {
                let mut sib = self.boxes[p].first_child;
                while self.boxes[sib as usize].next_sibling != NULL {
                    sib = self.boxes[sib as usize].next_sibling;
                }
                self.boxes[sib as usize].next_sibling = id;
            }
        }
        id
    }

    // Box tree is pushed in document order (parent before children), same
    // trick as Dom::iter_preorder — a loop over the index range.
    pub fn iter_preorder(&self) -> impl Iterator<Item = u32> {
        0u32..self.boxes.len() as u32
    }

    // JSON Lines, one object per DOM *element* — same shape as what
    // Chrome's DevTools console gives you for
    // `[...document.querySelectorAll('*')].map(el => ({...}))`:
    // tag/x/y/w/h/fs/mt/mb/disp, document-space coordinates. Meant to be
    // diffed against that output, not eyeballed.
    //
    // querySelectorAll('*') returns elements only — no text nodes (they
    // have no getBoundingClientRect) — so Tag::Root and Tag::Text are
    // skipped here too. An element with Display::None has no LayoutBox
    // (build_layout_tree skips the whole subtree), which we report as
    // x=y=w=h=0 — the same thing getBoundingClientRect() returns for a
    // display:none element in Chrome.
    pub fn dump(&self, dom: &Dom, styles: &[ComputedStyle]) -> String {
        let mut box_for_node: Vec<Option<u32>> = vec![None; dom.len()];
        for (i, bx) in self.boxes.iter().enumerate() {
            if let (Some(n), BoxKind::Block | BoxKind::Inline) = (bx.node_id, bx.kind) {
                box_for_node[n as usize] = Some(i as u32);
            }
        }

        let mut out = String::new();
        for id in dom.iter_preorder() {
            let tag = &dom.tags[id as usize];
            if matches!(tag, Tag::Root | Tag::Text) { continue; }

            let computed = &styles[id as usize];
            let (x, y, w, h) = box_for_node[id as usize]
                .map(|b| { let bx = &self.boxes[b as usize]; (bx.x, bx.y, bx.width, bx.height) })
                .unwrap_or((0.0, 0.0, 0.0, 0.0));

            let disp = match computed.reset.display {
                Display::Block  => "block",
                Display::Inline => "inline",
                Display::InlineBlock => "inline-block",
                Display::None   => "none",
            };

            out.push_str(&format!(
                r#"{{"tag":"{}","x":{},"y":{},"w":{},"h":{},"fs":"{}px","mt":"{}px","mb":"{}px","disp":"{}"}}"#,
                json_escape(&tag.html_name()),
                x, y, w, h,
                computed.inherited.font_size,
                computed.reset.margin_top,
                computed.reset.margin_bottom,
                disp,
            ));
            out.push('\n');
        }
        out
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"'  => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// Threaded through the whole recursive build — one flow, like the old flat
// preorder loop had, just now driven by recursion instead of a single loop.
struct Cursor {
    x: f32,
    y: f32,
    left: f32,
    right: f32,
    line_height: f32,
    base_line_height: f32,
    text_align: TextAlign,
    line_start: usize,
    pending_space: Option<f32>,
    // A word can have several styled fragments, as in hel<b>lo</b>.
    word_fragments: Vec<u32>,
    word_width: f32,
}

struct Builder<'a> {
    dom:        &'a Dom,
    styles:     &'a [ComputedStyle],
    text:       &'a Text,
    viewport_w: f32,
    tree:       LayoutTree,
}

impl<'a> Builder<'a> {
    fn finish_line(&mut self, cur: &mut Cursor, end: usize) {
        cur.pending_space = None;
        if cur.x > cur.left {
            let used = cur.x - cur.left;
            let free = (cur.right - cur.left - used).max(0.0);
            let offset = match cur.text_align {
                TextAlign::Left => 0.0,
                TextAlign::Center => free / 2.0,
                TextAlign::Right => free,
            };
            if offset != 0.0 {
                for box_ in &mut self.tree.boxes[cur.line_start..end] {
                    if box_.kind == BoxKind::Word {
                        box_.x += offset;
                    }
                }
            }
            cur.x = cur.left;
            cur.y += cur.line_height;
            cur.line_height = cur.base_line_height;
            cur.line_start = end;
        }
    }

    fn place_word(&mut self, cur: &mut Cursor) {
        let Some(&first) = cur.word_fragments.first() else { return };
        let gap = cur.pending_space.take().unwrap_or(0.0);
        if cur.x > cur.left {
            if cur.x + gap + cur.word_width > cur.right {
                self.finish_line(cur, first as usize);
            } else {
                cur.x += gap;
            }
        }
        for id in cur.word_fragments.drain(..) {
            let fragment = &mut self.tree.boxes[id as usize];
            let style = &self.styles[fragment.node_id.unwrap() as usize].inherited;
            fragment.x = cur.x;
            fragment.y = cur.y + style.font_size;
            cur.x += fragment.width;
            cur.line_height = cur.line_height.max(style.line_height);
        }
        cur.word_width = 0.0;
    }

    // Lays out `container_node`'s children under `container_box`, applying
    // the anonymous-box rule: a run of consecutive inline-level children
    // gets wrapped in a BoxKind::Anonymous only when the container also has
    // block-level children. A homogeneous container (all-block or
    // all-inline) needs no wrapper.
    fn layout_block_children(&mut self, container_node: u32, container_box: u32, cur: &mut Cursor) {
        let children: Vec<u32> = self.dom.children_of(container_node)
            .filter(|&c| self.styles[c as usize].reset.display != Display::None)
            .collect();

        let has_block  = children.iter().any(|&c| self.styles[c as usize].reset.display == Display::Block);
        let has_inline = children.iter().any(|&c| self.styles[c as usize].reset.display != Display::Block);

        if !(has_block && has_inline) {
            if has_block {
                for &child in &children {
                    self.layout_block_node(child, container_box, cur);
                }
            } else if has_inline {
                self.layout_inline_run(&children, container_box, cur);
            }
            return;
        }

        let mut run: Vec<u32> = Vec::new();
        for &child in &children {
            if self.styles[child as usize].reset.display == Display::Block {
                if !run.is_empty() {
                    self.flush_anon_run(&run, container_box, cur);
                    run.clear();
                }
                self.layout_block_node(child, container_box, cur);
            } else {
                run.push(child);
            }
        }
        if !run.is_empty() {
            self.flush_anon_run(&run, container_box, cur);
        }
    }

    fn flush_anon_run(&mut self, run: &[u32], container_box: u32, cur: &mut Cursor) {
        let anon = self.tree.push_box(container_box, BoxKind::Anonymous, None);
        let top = cur.y;
        self.tree.boxes[anon as usize].x = cur.left;
        self.tree.boxes[anon as usize].y = top;

        self.layout_inline_run(run, anon, cur);
        self.finish_line(cur, self.tree.boxes.len());

        self.tree.boxes[anon as usize].width  = (cur.right - cur.left).max(0.0);
        self.tree.boxes[anon as usize].height = (cur.y - top).max(0.0);
    }

    // Lays out one block-level DOM node: breaks to a fresh line first if the
    // cursor is mid-line, applies margin_top, recurses into its children,
    // then applies margin_bottom — same bookkeeping the old flat loop did,
    // just scoped to a single node instead of every preorder step.
    fn layout_block_node(&mut self, node: u32, parent_box: u32, cur: &mut Cursor) {
        let computed = &self.styles[node as usize];
        let margin_top    = computed.reset.margin_top;
        let margin_bottom = computed.reset.margin_bottom;
        let mut margin_left = computed.reset.margin_left;
        let mut margin_right = computed.reset.margin_right;
        let padding_top = computed.reset.padding_top;
        let padding_right = computed.reset.padding_right;
        let padding_bottom = computed.reset.padding_bottom;
        let padding_left = computed.reset.padding_left;

        self.place_word(cur);
        self.finish_line(cur, self.tree.boxes.len());
        cur.y += margin_top;

        let available = (cur.right - cur.left).max(0.0);
        let available_content = (available - margin_left - margin_right - padding_left - padding_right).max(0.0);
        let mut content_width = computed.reset.width.unwrap_or(available_content);
        if let Some(max_width) = computed.reset.max_width {
            content_width = content_width.min(max_width);
        }
        let remaining = (available - margin_left - margin_right - padding_left - padding_right - content_width).max(0.0);
        match (computed.reset.margin_left_auto, computed.reset.margin_right_auto) {
            (true, true) => {
                margin_left = remaining / 2.0;
                margin_right = remaining / 2.0;
            }
            (true, false) => margin_left = remaining,
            (false, true) => margin_right = remaining,
            (false, false) => {}
        }

        let border_left = cur.left + margin_left;
        let left = border_left + padding_left;
        let right = left + content_width;

        let b = self.tree.push_box(parent_box, BoxKind::Block, Some(node));
        let top = cur.y;
        self.tree.boxes[b as usize].x = border_left;
        self.tree.boxes[b as usize].y = top;

        let mut inner = Cursor {
            x: left,
            y: cur.y + padding_top,
            left,
            right,
            line_height: computed.inherited.line_height,
            base_line_height: computed.inherited.line_height,
            text_align: computed.inherited.text_align,
            line_start: self.tree.boxes.len(),
            pending_space: None,
            word_fragments: Vec::new(),
            word_width: 0.0,
        };
        self.layout_block_children(node, b, &mut inner);
        self.finish_line(&mut inner, self.tree.boxes.len());

        self.tree.boxes[b as usize].width  = content_width + padding_left + padding_right;
        self.tree.boxes[b as usize].height = (inner.y - top).max(0.0) + padding_bottom;
        cur.y = inner.y + padding_bottom + margin_bottom;
        cur.x = cur.left;
        cur.line_start = self.tree.boxes.len();
    }

    fn layout_inline_run(&mut self, nodes: &[u32], parent_box: u32, cur: &mut Cursor) {
        for &node in nodes {
            self.layout_inline_node(node, parent_box, cur);
        }
        self.place_word(cur);
    }

    // Flattens one inline-level DOM node into the running flow: measures
    // and wraps its own words (if it's a Text node), then recurses into its
    // children in the same flow — this is how <b>/<i> nested inside <a>
    // keep contributing to the same line without their own block box.
    fn layout_inline_node(&mut self, node: u32, parent_box: u32, cur: &mut Cursor) {
        let computed = &self.styles[node as usize];
        if computed.reset.display == Display::None { return; }

        // Malformed markup can nest a block inside inline content — fall
        // back to block layout rather than silently mis-measuring it.
        if computed.reset.display == Display::Block {
            self.layout_block_node(node, parent_box, cur);
            return;
        }

        let inline_box = self.tree.push_box(parent_box, BoxKind::Inline, Some(node));
        let start_x = cur.x;
        let start_y = cur.y;
        self.tree.boxes[inline_box as usize].x = start_x;
        self.tree.boxes[inline_box as usize].y = start_y;

        if let Some(td) = self.dom.text_data_of(node) {
            let bytes = self.dom.text_bytes(td);
            let font_size   = computed.inherited.font_size;
            let mut offset = td.text_start;
            for run in bytes.chunk_by(|a, b| collapsible_space(*a) == collapsible_space(*b)) {
                let start = offset;
                offset += run.len() as u32;
                if collapsible_space(run[0]) {
                    self.place_word(cur);
                    if cur.x > cur.left && cur.pending_space.is_none() {
                        cur.pending_space = Some(self.text.measure_styled(" ", font_size, computed.inherited.bold) as f32);
                    }
                    continue;
                }

                let word = std::str::from_utf8(run).expect("DOM text is UTF-8");
                let w = self.text.measure_styled(word, font_size, computed.inherited.bold) as f32;
                let wb = self.tree.push_box(inline_box, BoxKind::Word, Some(node));
                let wbx = &mut self.tree.boxes[wb as usize];
                wbx.width  = w;
                wbx.height = font_size;
                wbx.text_start = start;
                wbx.text_len   = word.len() as u32;

                cur.word_fragments.push(wb);
                cur.word_width += w;
            }
        }

        let children: Vec<u32> = self.dom.children_of(node).collect();
        for child in children {
            self.layout_inline_node(child, inline_box, cur);
        }
    }
}

pub fn build_layout_tree(dom: &Dom, styles: &[ComputedStyle], viewport_w: f32, text: &Text) -> LayoutTree {
    let mut b = Builder {
        dom, styles, text, viewport_w,
        tree: LayoutTree { boxes: Vec::with_capacity(dom.len()) },
    };

    let root_box = b.tree.push_box(NULL, BoxKind::Block, None);
    b.tree.boxes[root_box as usize].x = MARGIN_X;
    b.tree.boxes[root_box as usize].y = TOP_MARGIN;

    let mut cur = Cursor {
        x: MARGIN_X,
        y: TOP_MARGIN,
        left: MARGIN_X,
        right: viewport_w - MARGIN_X,
        line_height: Inherited::root_defaults().line_height,
        base_line_height: Inherited::root_defaults().line_height,
        text_align: TextAlign::Left,
        line_start: b.tree.boxes.len(),
        pending_space: None,
        word_fragments: Vec::new(),
        word_width: 0.0,
    };
    b.layout_block_children(0, root_box, &mut cur); // dom node 0 is the synthetic Root
    b.finish_line(&mut cur, b.tree.boxes.len());

    let root = &mut b.tree.boxes[root_box as usize];
    root.width  = viewport_w - 2.0 * MARGIN_X;
    root.height = (cur.y - TOP_MARGIN).max(0.0);

    // Word placement and line alignment are now final. Bound each inline
    // element by its children, working from the leaves up.
    for id in (0..b.tree.boxes.len()).rev() {
        if b.tree.boxes[id].kind != BoxKind::Inline { continue; }
        let mut child = b.tree.boxes[id].first_child;
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        while child != NULL {
            let bx = &b.tree.boxes[child as usize];
            if bx.width > 0.0 {
                let (y, height) = if bx.kind == BoxKind::Word {
                    (bx.y - bx.height, styles[bx.node_id.unwrap() as usize].inherited.line_height)
                } else {
                    (bx.y, bx.height)
                };
                left = left.min(bx.x);
                top = top.min(y);
                right = right.max(bx.x + bx.width);
                bottom = bottom.max(y + height);
            }
            child = bx.next_sibling;
        }
        if left.is_finite() {
            let bx = &mut b.tree.boxes[id];
            (bx.x, bx.y, bx.width, bx.height) = (left, top, right - left, bottom - top);
        }
    }
    b.tree
}
