// ============================================================
//  macondo — layout
//  Phase 3 only: Dom + ComputedStyle -> LayoutTree, a real box
//  tree in f32 document space. No scroll, no viewport offset, no
//  pixels, no TextRuns — paint.rs walks this tree to build those.
// ============================================================
use crate::parse::dom::{Dom, NULL};
use crate::style::{ComputedStyle, Display};
use crate::text::Text;

const MARGIN_X:  f32 = 40.0;
const TOP_MARGIN: f32 = 20.0;
const WORD_GAP:  f32 = 6.0;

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

    pub fn dump(&self, dom: &Dom, styles: &[ComputedStyle]) {
        if !self.boxes.is_empty() {
            self.dump_node(0, 0, dom, styles);
        }
    }

    fn dump_node(&self, id: u32, depth: usize, dom: &Dom, styles: &[ComputedStyle]) {
        let bx = &self.boxes[id as usize];
        let indent = "  ".repeat(depth);
        let tag = bx.node_id
            .map(|n| format!("{:?}", dom.tags[n as usize]))
            .unwrap_or_else(|| "anon".to_string());
        let font_size = bx.node_id
            .map(|n| format!("{:.1}", styles[n as usize].inherited.font_size))
            .unwrap_or_else(|| "-".to_string());
        let text = if bx.kind == BoxKind::Word {
            std::str::from_utf8(&dom.text_buf[bx.text_start as usize..(bx.text_start + bx.text_len) as usize])
                .unwrap_or("?")
        } else {
            ""
        };
        println!(
            "{indent}<{tag}> {:?} x={:.1} y={:.1} w={:.1} h={:.1} font={} {:?}",
            bx.kind, bx.x, bx.y, bx.width, bx.height, font_size, text
        );

        let mut child = bx.first_child;
        while child != NULL {
            self.dump_node(child, depth + 1, dom, styles);
            child = self.boxes[child as usize].next_sibling;
        }
    }
}

// Threaded through the whole recursive build — one flow, like the old flat
// preorder loop had, just now driven by recursion instead of a single loop.
struct Cursor { x: f32, y: f32 }

struct Builder<'a> {
    dom:        &'a Dom,
    styles:     &'a [ComputedStyle],
    text:       &'a Text,
    viewport_w: f32,
    tree:       LayoutTree,
}

impl<'a> Builder<'a> {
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
        self.tree.boxes[anon as usize].x = MARGIN_X;
        self.tree.boxes[anon as usize].y = top;

        self.layout_inline_run(run, anon, cur);

        self.tree.boxes[anon as usize].width  = self.viewport_w - 2.0 * MARGIN_X;
        self.tree.boxes[anon as usize].height = (cur.y - top).max(0.0);
    }

    // Lays out one block-level DOM node: breaks to a fresh line first if the
    // cursor is mid-line, applies margin_top, recurses into its children,
    // then applies margin_bottom — same bookkeeping the old flat loop did,
    // just scoped to a single node instead of every preorder step.
    fn layout_block_node(&mut self, node: u32, parent_box: u32, cur: &mut Cursor) {
        let computed = &self.styles[node as usize];
        let line_height   = computed.inherited.line_height;
        let margin_top    = computed.reset.margin_top;
        let margin_bottom = computed.reset.margin_bottom;

        if cur.x > MARGIN_X {
            cur.x = MARGIN_X;
            cur.y += line_height;
        }
        cur.y += margin_top;

        let b = self.tree.push_box(parent_box, BoxKind::Block, Some(node));
        let top = cur.y;
        self.tree.boxes[b as usize].x = MARGIN_X;
        self.tree.boxes[b as usize].y = top;

        self.layout_block_children(node, b, cur);

        self.tree.boxes[b as usize].width  = self.viewport_w - 2.0 * MARGIN_X;
        self.tree.boxes[b as usize].height = (cur.y - top).max(0.0);
        cur.y += margin_bottom;
    }

    fn layout_inline_run(&mut self, nodes: &[u32], parent_box: u32, cur: &mut Cursor) {
        for &node in nodes {
            self.layout_inline_node(node, parent_box, cur);
        }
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
            let s = std::str::from_utf8(bytes).unwrap_or("?");
            let font_size   = computed.inherited.font_size;
            let line_height = computed.inherited.line_height;

            for word in s.split_whitespace() {
                let w = self.text.measure(word, font_size) as f32;
                if cur.x + w + WORD_GAP > self.viewport_w - MARGIN_X && cur.x > MARGIN_X {
                    cur.x = MARGIN_X;
                    cur.y += line_height;
                }

                let word_start = td.text_start + (word.as_ptr() as usize - s.as_ptr() as usize) as u32;
                let wb = self.tree.push_box(inline_box, BoxKind::Word, Some(node));
                let wbx = &mut self.tree.boxes[wb as usize];
                wbx.x = cur.x;
                wbx.y = cur.y;
                wbx.width  = w;
                wbx.height = font_size;
                wbx.text_start = word_start;
                wbx.text_len   = word.len() as u32;

                cur.x += w + WORD_GAP;
            }
        }

        let children: Vec<u32> = self.dom.children_of(node).collect();
        self.layout_inline_run(&children, inline_box, cur);

        // An inline box that wraps across lines can't be one rectangle —
        // this is a best-effort bounding width/height, informational only
        // (paint reads Word boxes directly, never this one).
        self.tree.boxes[inline_box as usize].width  = (cur.x - start_x).max(0.0);
        self.tree.boxes[inline_box as usize].height = computed.inherited.line_height;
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

    let mut cur = Cursor { x: MARGIN_X, y: TOP_MARGIN };
    b.layout_block_children(0, root_box, &mut cur); // dom node 0 is the synthetic Root

    let root = &mut b.tree.boxes[root_box as usize];
    root.width  = viewport_w - 2.0 * MARGIN_X;
    root.height = (cur.y - TOP_MARGIN).max(0.0);

    b.tree
}
