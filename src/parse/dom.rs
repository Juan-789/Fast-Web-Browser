// ============================================================
//  macondo — flat DOM
//  Structure of Arrays. No pointer chasing. No per-node allocs.
//  Every node is just an index into parallel Vecs.
// ============================================================

#[derive(Debug, Clone, PartialEq, Eq)]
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
    Unknown(String),
    Root,
    Text,
}

impl Tag {
    pub fn from_bytes(s: &[u8]) -> Self {
        match s {
            b"html"      => Tag::Html,
            b"head"      => Tag::Head,
            b"body"      => Tag::Body,
            b"title"     => Tag::Title,
            b"base"      => Tag::Base,
            b"meta"      => Tag::Meta,
            b"link"      => Tag::Link,
            // sectioning
            b"header"    => Tag::Header,
            b"footer"    => Tag::Footer,
            b"nav"       => Tag::Nav,
            b"main"      => Tag::Main,
            b"article"   => Tag::Article,
            b"section"   => Tag::Section,
            b"aside"     => Tag::Aside,
            // headings
            b"h1"        => Tag::H1,
            b"h2"        => Tag::H2,
            b"h3"        => Tag::H3,
            b"h4"        => Tag::H4,
            b"h5"        => Tag::H5,
            b"h6"        => Tag::H6,
            // grouping
            b"div"       => Tag::Div,
            b"p"         => Tag::P,
            b"hr"        => Tag::Hr,
            b"pre"       => Tag::Pre,
            b"blockquote"=> Tag::Blockquote,
            b"ol"        => Tag::Ol,
            b"ul"        => Tag::Ul,
            b"li"        => Tag::Li,
            b"dl"        => Tag::Dl,
            b"dt"        => Tag::Dt,
            b"dd"        => Tag::Dd,
            b"figure"    => Tag::Figure,
            b"figcaption"=> Tag::Figcaption,
            // inline
            b"span"      => Tag::Span,
            b"a"         => Tag::A,
            b"em"        => Tag::Em,
            b"strong"    => Tag::Strong,
            b"u"         => Tag::U,
            b"i"         => Tag::I,
            b"b"         => Tag::B,
            b"s"         => Tag::S,
            b"small"     => Tag::Small,
            b"mark"      => Tag::Mark,
            b"sub"       => Tag::Sub,
            b"sup"       => Tag::Sup,
            b"abbr"      => Tag::Abbr,
            b"code"      => Tag::Code,
            b"br"        => Tag::Br,
            b"wbr"       => Tag::Wbr,
            // media
            b"img"       => Tag::Img,
            b"audio"     => Tag::Audio,
            b"video"     => Tag::Video,
            b"source"    => Tag::Source,
            b"track"     => Tag::Track,
            b"canvas"    => Tag::Canvas,
            b"svg"       => Tag::Svg,
            // forms
            b"form"      => Tag::Form,
            b"input"     => Tag::Input,
            b"button"    => Tag::Button,
            b"select"    => Tag::Select,
            b"option"    => Tag::Option,
            b"textarea"  => Tag::Textarea,
            b"label"     => Tag::Label,
            b"fieldset"  => Tag::Fieldset,
            b"legend"    => Tag::Legend,
            // tables
            b"table"     => Tag::Table,
            b"thead"     => Tag::Thead,
            b"tbody"     => Tag::Tbody,
            b"tfoot"     => Tag::Tfoot,
            b"tr"        => Tag::Tr,
            b"th"        => Tag::Th,
            b"td"        => Tag::Td,
            b"caption"   => Tag::Caption,
            b"colgroup"  => Tag::Colgroup,
            b"col"       => Tag::Col,
            // skip content
            b"script"    => Tag::Script,
            b"style"     => Tag::Style,
            b"noscript"  => Tag::Noscript,
            b"template"  => Tag::Template,
            b"iframe"    => Tag::Iframe,
            _            => Tag::Unknown(String::from_utf8_lossy(s).into_owned()),
        }
    }

    pub fn is_void(&self) -> bool {
        matches!(self,
            Tag::Img | Tag::Br | Tag::Hr | Tag::Input | Tag::Meta |
            Tag::Link | Tag::Base | Tag::Source | Tag::Track |
            Tag::Wbr | Tag::Col
        )
    }
    pub fn swallow_contents(&self) -> bool {
        matches!(self,
            Tag::Script | Tag::Style | Tag::Noscript |
            Tag::Template | Tag::Iframe | Tag::Svg | Tag::Canvas
        )
    }

    // The lowercase HTML tag name, matching `Element.tagName.toLowerCase()` —
    // used to compare our layout dump against a browser's.
    pub fn html_name(&self) -> String {
        match self {
            Tag::Unknown(name) => name.clone(),
            other => format!("{:?}", other).to_lowercase(),
        }
    }
}

// Source location — every node carries this for error diagnostics
#[derive(Debug, Clone, Copy, Default)]
pub struct Span {   // what the node spans.
    pub byte_start: u32,
    pub byte_end:   u32,
    pub line:       u32,
    pub col:        u32,
}

// Inline text span — rich text inside any node (your fix for HTML's broken content model)
#[derive(Debug, Clone)]
pub struct TextData {
    pub text_start: u32,   // offset into Dom::text_buf
    pub text_len:   u32,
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
    pub text_data:   Vec<Option<TextData>>, // per node (empty if not a text container)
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
            text_data:   Vec::with_capacity(1024),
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
        self.text_data.clear();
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
        self.text_data.push(None);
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
    pub fn push_text_node(&mut self, parent: u32, text: &[u8], span: Span) -> u32 {
        let start = self.text_buf.len() as u32;
        self.text_buf.extend_from_slice(text);
        let node = self.push_node(Tag::Text, parent, span);
        self.text_data[node as usize] = Some(TextData {
            text_start: start,
            text_len: text.len() as u32,
        });
        node
    }

    // Bump-allocate an attribute list into string_buf and wire up this node's range.
    pub fn push_attrs(&mut self, node: u32, attrs: &[(Vec<u8>, Vec<u8>)]) {
        let start = self.attr_keys.len() as u32;
        for (k, v) in attrs {
            let k_off = self.string_buf.len() as u32;
            self.string_buf.extend_from_slice(k);
            self.attr_keys.push((k_off, k.len() as u32));

            let v_off = self.string_buf.len() as u32;
            self.string_buf.extend_from_slice(v);
            self.attr_vals.push((v_off, v.len() as u32));
        }
        self.attr_ranges[node as usize] = (start, attrs.len() as u32);
    }

    pub fn attr(&self, node: u32, key: &[u8]) -> Option<&[u8]> {
        let (start, count) = self.attr_ranges[node as usize];
        for i in start..start + count {
            let (k_off, k_len) = self.attr_keys[i as usize];
            if &self.string_buf[k_off as usize..(k_off + k_len) as usize] == key {
                let (v_off, v_len) = self.attr_vals[i as usize];
                return Some(&self.string_buf[v_off as usize..(v_off + v_len) as usize]);
            }
        }
        None
    }

    pub fn text_data_of(&self, node: u32) -> Option <&TextData> {
        self.text_data[node as usize].as_ref()
    }

    pub fn text_bytes(&self, span: &TextData) -> &[u8] {
        let s = span.text_start as usize;
        let e = s + span.text_len as usize;
        &self.text_buf[s..e]
    }

    // Pre-order traversal is just a loop — your flat layout makes this free
    pub fn iter_preorder(&self) -> impl Iterator<Item = u32> {
        0u32..self.tags.len() as u32
    }

    pub fn children_of<'a>(&'a self, node: u32) -> ChildIter<'a> {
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
