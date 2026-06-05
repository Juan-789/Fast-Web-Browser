// ============================================================
//  pilgrim — flat DOM
//  Structure of Arrays. No pointer chasing. No per-node allocs.
//  Every node is just an index into parallel Vecs.
// ============================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Tag {
    // document
    Html, Head, Body, Title, Base, Meta, Link,
    // sectioning
    Header, Footer, Nav, Main, Article, Section, Aside,
    // headings
    H1, H2, H3, H4, H5, H6,
    // grouping
    Div, P, Hr, Pre, Blockquote, Ol, Ul, Li, Dl, Dt, Dd, Figure, Figcaption,
    // inline
    Span, A, Em, Strong, U, I, B, S, Small, Mark, Sub, Sup, Abbr, Code, Br, Wbr,
    // media
    Img, Audio, Video, Source, Track, Canvas, Svg,
    // forms
    Form, Input, Button, Select, Option, Textarea, Label, Fieldset, Legend,
    // tables
    Table, Thead, Tbody, Tfoot, Tr, Th, Td, Caption, Colgroup, Col,
    // skip content entirely
    Script, Style, Noscript, Template, Iframe,
    // internal
    Unknown,
    Root,
}

impl Tag {
    pub fn from_bytes(s: &[u8]) -> Self {
        match s {
            b"html"   => Tag::Html,
            b"head"   => Tag::Head,
            b"style"  => Tag::Style,
            b"body"   => Tag::Body,
            b"div"    => Tag::Div,
            b"span"   => Tag::Span,
            b"p"      => Tag::P,
            b"a"      => Tag::A,
            b"img"    => Tag::Img,
            b"br"     => Tag::Br,
            b"h1"     => Tag::H1,
            b"h2"     => Tag::H2,
            b"h3"     => Tag::H3,
            b"h4"     => Tag::H4,
            b"h5"     => Tag::H5,
            b"h6"     => Tag::H6,
            b"ul"     => Tag::Ul,
            b"ol"     => Tag::Ol,
            b"li"     => Tag::Li,
            b"strong" => Tag::Strong,
            b"em"     => Tag::Em,
            b"u"      => Tag::U,
            b"title"  => Tag::Title,
            b"script" => Tag::Script,
            _         => Tag::Unknown,
        }
    }

    pub fn is_void(&self) -> bool {
        matches!(self, Tag::Img | Tag::Br)
    }
}

// Source location — every node carries this for error diagnostics
#[derive(Debug, Clone, Copy, Default)]
pub struct Span {
    pub byte_start: u32,
    pub byte_end:   u32,
    pub line:       u32,
    pub col:        u32,
}

// Inline text span — rich text inside any node (your fix for HTML's broken content model)
#[derive(Debug, Clone)]
pub struct TextSpan {
    pub text_start: u32,   // offset into Dom::text_buf
    pub text_len:   u32,
    pub bold:       bool,
    pub italic:     bool,
    pub underline:  bool,
    pub color:      Option<u32>, // ARGB
}

pub const NULL: u32 = u32::MAX; // no parent / no sibling / no child

// ---- The flat DOM ----
// All parallel. node N lives at index N in every Vec.
pub struct Dom {
    // topology
    pub tags:         Vec<Tag>,
    pub parents:      Vec<u32>,
    pub first_child:  Vec<u32>,
    pub next_sibling: Vec<u32>,

    // attributes — bump allocated, (start, count) per node
    pub attr_ranges:  Vec<(u32, u32)>,  // (start, count) into attr_pool
    pub attr_keys:    Vec<(u32, u32)>,  // (offset, len) into string_buf
    pub attr_vals:    Vec<(u32, u32)>,  // (offset, len) into string_buf

    // rich text content — bump allocated
    pub text_spans:   Vec<Vec<TextSpan>>, // per node (empty if not a text container)
    pub text_buf:     Vec<u8>,            // all text concatenated, no nulls

    // diagnostics
    pub spans:        Vec<Span>,

    // shared string storage
    pub string_buf:   Vec<u8>,
}

impl Dom {
    pub fn new() -> Self {
        let mut dom = Self {
            tags:         Vec::with_capacity(1024),
            parents:      Vec::with_capacity(1024),
            first_child:  Vec::with_capacity(1024),
            next_sibling: Vec::with_capacity(1024),
            attr_ranges:  Vec::with_capacity(1024),
            attr_keys:    Vec::new(),
            attr_vals:    Vec::new(),
            text_spans:   Vec::with_capacity(1024),
            text_buf:     Vec::with_capacity(16 * 1024),
            spans:        Vec::with_capacity(1024),
            string_buf:   Vec::with_capacity(4 * 1024),
        };
        // node 0 is always the synthetic root
        dom.push_node(Tag::Root, NULL, Span::default());
        dom
    }

    // Reuse allocation across page loads — zero new heap pressure
    pub fn clear(&mut self) {
        self.tags.clear();
        self.parents.clear();
        self.first_child.clear();
        self.next_sibling.clear();
        self.attr_ranges.clear();
        self.attr_keys.clear();
        self.attr_vals.clear();
        self.text_spans.clear();
        self.text_buf.clear();
        self.spans.clear();
        self.string_buf.clear();
        // re-insert synthetic root
        self.push_node(Tag::Root, NULL, Span::default());
    }

    pub fn len(&self) -> usize { self.tags.len() }

    pub fn push_node(&mut self, tag: Tag, parent: u32, span: Span) -> u32 {
        let id = self.tags.len() as u32;
        self.tags.push(tag);
        self.parents.push(parent);
        self.first_child.push(NULL);
        self.next_sibling.push(NULL);
        self.attr_ranges.push((0, 0));
        self.text_spans.push(Vec::new());
        self.spans.push(span);

        // wire into parent's child list
        if parent != NULL {
            let parent = parent as usize;
            if self.first_child[parent] == NULL {
                self.first_child[parent] = id;
            } else {
                // walk siblings to find the last one
                let mut sib = self.first_child[parent];
                while self.next_sibling[sib as usize] != NULL {
                    sib = self.next_sibling[sib as usize];
                }
                self.next_sibling[sib as usize] = id;
            }
        }
        id
    }

    // Append a rich text span to a node — works on EVERY node, no exceptions
    pub fn push_text(&mut self, node: u32, text: &[u8], bold: bool, italic: bool, underline: bool) {
        let start = self.text_buf.len() as u32;
        self.text_buf.extend_from_slice(text);
        self.text_spans[node as usize].push(TextSpan {
            text_start: start,
            text_len:   text.len() as u32,
            bold,
            italic,
            underline,
            color: None,
        });
    }

    pub fn text_of(&self, node: u32) -> impl Iterator<Item = &TextSpan> {
        self.text_spans[node as usize].iter()
    }

    pub fn text_bytes(&self, span: &TextSpan) -> &[u8] {
        let s = span.text_start as usize;
        let e = s + span.text_len as usize;
        &self.text_buf[s..e]
    }

    // Pre-order traversal is just a loop — your flat layout makes this free
    pub fn iter_preorder(&self) -> impl Iterator<Item = u32> {
        0u32..self.tags.len() as u32
    }

    pub fn children_of(&self, node: u32) -> ChildIter {
        ChildIter { dom: self, current: self.first_child[node as usize] }
    }

    pub fn ram_bytes(&self) -> usize {
        self.tags.len()
            + self.parents.len() * 4
            + self.first_child.len() * 4
            + self.next_sibling.len() * 4
            + self.text_buf.len()
            + self.string_buf.len()
    }
}

pub struct ChildIter<'a> {
    dom:     &'a Dom,
    current: u32,
}

impl<'a> Iterator for ChildIter<'a> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.current == NULL { return None; }
        let id = self.current;
        self.current = self.dom.next_sibling[id as usize];
        Some(id)
    }
}
