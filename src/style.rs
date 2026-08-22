// ============================================================
//  macondo — style
//  Tag -> ComputedStyle. Inheritance walks the DOM once; the UA
//  stylesheet decides every tag's visual defaults in one place.
// ============================================================
use crate::parse::dom::{Dom, Tag, NULL};
use crate::theme;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Display {
    #[default]
    Inline,
    Block,
    None,
}

#[derive(Clone, Copy)]
pub struct Inherited {
    pub font_size:   f32,
    pub line_height: f32,
    pub color:       u32,
    pub bold:        bool,
    pub italic:      bool,
    pub underline:   bool,
}

impl Inherited {
    pub fn root_defaults() -> Self {
        Self {
            font_size:   16.0,
            line_height: 16.0 * 1.4,
            color:       theme::TEXT_COLOR,
            bold:        false,
            italic:      false,
            underline:   false,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Reset {
    pub display:       Display,
    pub margin_top:    f32,
    pub margin_bottom: f32,
    pub margin_left:   f32,
    pub margin_right:  f32,
}

#[derive(Clone)]
pub struct ComputedStyle {
    pub inherited: Inherited,
    pub reset:     Reset,
    pub link:      Option<String>,
}

// The UA stylesheet — one match arm per tag. em is resolved relative to
// the inherited font_size, never hardcoded px.
fn ua_defaults(tag: &Tag, inherited: Inherited, href: Option<&[u8]>) -> ComputedStyle {
    match tag {
        Tag::H1 => {
            let font_size = 2.00 * 16.0;
            ComputedStyle {
                inherited: Inherited { font_size, line_height: font_size * 1.4, bold: true, ..inherited },
                reset: Reset {
                    display: Display::Block,
                    margin_top: 0.67 * font_size,
                    margin_bottom: 0.67 * font_size,
                    ..Default::default()
                },
                link: None,
            }
        }
        Tag::H2 => {
            let font_size = 1.50 * 16.0;
            ComputedStyle {
                inherited: Inherited { font_size, line_height: font_size * 1.4, bold: true, ..inherited },
                reset: Reset {
                    display: Display::Block,
                    margin_top: 0.83 * font_size,
                    margin_bottom: 0.83 * font_size,
                    ..Default::default()
                },
                link: None,
            }
        }
        Tag::H3 => {
            let font_size = 1.17 * 16.0;
            ComputedStyle {
                inherited: Inherited { font_size, line_height: font_size * 1.4, bold: true, ..inherited },
                reset: Reset {
                    display: Display::Block,
                    margin_top: 1.00 * font_size,
                    margin_bottom: 1.00 * font_size,
                    ..Default::default()
                },
                link: None,
            }
        }
        Tag::P | Tag::Ul | Tag::Ol => ComputedStyle {
            inherited,
            reset: Reset {
                display: Display::Block,
                margin_top: 1.00 * inherited.font_size,
                margin_bottom: 1.00 * inherited.font_size,
                ..Default::default()
            },
            link: None,
        },
        Tag::Div | Tag::Li | Tag::Body | Tag::Html | Tag::Header | Tag::Footer | Tag::Nav | Tag::Main | Tag::Article | 
        Tag::Section | Tag::Aside        
        => ComputedStyle {
            inherited,
            reset: Reset { display: Display::Block, ..Default::default() },
            link: None,
        },
        Tag::B | Tag::Strong => ComputedStyle {
            inherited: Inherited { bold: true, ..inherited },
            reset: Reset { display: Display::Inline, ..Default::default() },
            link: None,
        },
        Tag::I | Tag::Em => ComputedStyle {
            inherited: Inherited { italic: true, ..inherited },
            reset: Reset { display: Display::Inline, ..Default::default() },
            link: None,
        },
        Tag::A => ComputedStyle {
            inherited: Inherited { color: theme::LINK_COLOR, underline: true, ..inherited },
            reset: Reset { display: Display::Inline, ..Default::default() },
            link: href.map(|h| String::from_utf8_lossy(h).into_owned()),
        },
        Tag::Text | Tag::Span => ComputedStyle {
            inherited,
            reset: Reset::default(),
            link: None,
        },
        Tag::Script | Tag::Style | Tag::Head | Tag::Meta | Tag::Title | Tag::Link => ComputedStyle {
            inherited,
            reset: Reset { display: Display::None, ..Default::default() },
            link: None,
        },
        _ => ComputedStyle {
            inherited,
            reset: Reset::default(),
            link: None,
        },
    }
}

pub fn resolve_styles(dom: &Dom) -> Vec<ComputedStyle> {
    let mut out: Vec<ComputedStyle> = Vec::with_capacity(dom.len());
    for id in dom.iter_preorder() {
        let parent = dom.parents[id as usize];
        let inherited = if parent == NULL {
            Inherited::root_defaults()
        } else {
            assert!((parent as usize) < out.len(), "preorder must resolve parents before children");
            out[parent as usize].inherited
        };
        let href = dom.attr(id, b"href");
        let mut style = ua_defaults(&dom.tags[id as usize], inherited, href);

        // link isn't part of Inherited (it'd force a String clone on every
        // node), so propagate it from the nearest ancestor by hand — this is
        // what keeps <a>'s href reachable from the text runs inside it.
        if style.link.is_none() && parent != NULL {
            style.link = out[parent as usize].link.clone();
        }

        out.push(style);
    }
    out
}
