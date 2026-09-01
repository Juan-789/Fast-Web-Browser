// ============================================================
//  macondo — style
//  Tag -> ComputedStyle. Inheritance walks the DOM once; the UA
//  stylesheet decides every tag's visual defaults in one place.
// ============================================================
use std::collections::HashMap;

use crate::css::AuthorStyleSet;
use crate::css::properties::PropertyId;
use crate::css::values::{CssValue, Keyword, Length, LengthUnit};
use crate::parse::dom::{Dom, Tag, NULL};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Display {
    #[default]
    Inline,
    Block,
    InlineBlock,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub struct Inherited {
    pub font_size:   f32,
    pub line_height: f32,
    pub color:       u32,
    pub bold:        bool,
    pub italic:      bool,
    pub underline:   bool,
    pub text_align:  TextAlign,
}

impl Inherited {
    pub fn root_defaults() -> Self {
        Self {
            font_size:   16.0,
            line_height: 16.0 * 1.4,
            color:       theme::PAGE_TEXT_COLOR,
            bold:        false,
            italic:      false,
            underline:   false,
            text_align:  TextAlign::Left,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Reset {
    pub display:       Display,
    pub background_color: u32, // transparent ARGB
    pub width: Option<f32>,
    pub max_width: Option<f32>,
    pub margin_top:    f32,
    pub margin_bottom: f32,
    pub margin_left:   f32,
    pub margin_right:  f32,
    pub margin_left_auto: bool,
    pub margin_right_auto: bool,
    pub padding_top: f32,
    pub padding_right: f32,
    pub padding_bottom: f32,
    pub padding_left: f32,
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
            inherited: Inherited { color: theme::PAGE_LINK_COLOR, underline: true, ..inherited },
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
    let author = AuthorStyleSet::from_dom(dom);
    resolve_styles_with_author(dom, &author)
}

pub fn resolve_styles_with_author(dom: &Dom, author: &AuthorStyleSet) -> Vec<ComputedStyle> {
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
        let winners = author.winning_declarations(dom, id);
        let parent_style = (parent != NULL).then(|| &out[parent as usize]);
        let root_font_size = out
            .iter()
            .enumerate()
            .find(|(index, _)| dom.tags[*index] == Tag::Html)
            .map(|(_, style)| style.inherited.font_size)
            .unwrap_or_else(|| Inherited::root_defaults().font_size);
        apply_author(&mut style, parent_style, root_font_size, &winners);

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

fn apply_author(
    style: &mut ComputedStyle,
    parent: Option<&ComputedStyle>,
    root_font_size: f32,
    winners: &HashMap<PropertyId, crate::css::Declaration>,
) {
    let initial = Inherited::root_defaults();
    let old_font_size = style.inherited.font_size;

    if let Some(value) = value(winners, PropertyId::FontSize) {
        style.inherited.font_size = match value {
            CssValue::Length(length) => resolve_font_size(length, parent, root_font_size),
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.map_or(initial.font_size, |p| p.inherited.font_size)
            }
            CssValue::Keyword(Keyword::Initial) => initial.font_size,
            _ => style.inherited.font_size,
        };
    }
    if style.inherited.font_size != old_font_size
        && !winners.contains_key(&PropertyId::LineHeight)
    {
        style.inherited.line_height = style.inherited.font_size * 1.4;
    }

    if let Some(value) = value(winners, PropertyId::Color) {
        style.inherited.color = match value {
            CssValue::Color(color) => color.0,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.map_or(initial.color, |p| p.inherited.color)
            }
            CssValue::Keyword(Keyword::Initial) => initial.color,
            _ => style.inherited.color,
        };
    }
    if let Some(value) = value(winners, PropertyId::BackgroundColor) {
        style.reset.background_color = match value {
            CssValue::Color(color) => color.0,
            CssValue::Keyword(Keyword::Inherit) => {
                parent.map_or(0, |p| p.reset.background_color)
            }
            CssValue::Keyword(Keyword::Initial | Keyword::Unset) => 0,
            _ => style.reset.background_color,
        };
    }
    if let Some(value) = value(winners, PropertyId::FontWeight) {
        style.inherited.bold = match value {
            CssValue::Keyword(Keyword::Bold) => true,
            CssValue::Keyword(Keyword::Normal | Keyword::Initial) => false,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.is_some_and(|p| p.inherited.bold)
            }
            _ => style.inherited.bold,
        };
    }
    if let Some(value) = value(winners, PropertyId::FontStyle) {
        style.inherited.italic = match value {
            CssValue::Keyword(Keyword::Italic) => true,
            CssValue::Keyword(Keyword::Normal | Keyword::Initial) => false,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.is_some_and(|p| p.inherited.italic)
            }
            _ => style.inherited.italic,
        };
    }
    if let Some(value) = value(winners, PropertyId::TextDecorationLine) {
        style.inherited.underline = match value {
            CssValue::Keyword(Keyword::Underline) => true,
            CssValue::Keyword(Keyword::None | Keyword::Initial) => false,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.is_some_and(|p| p.inherited.underline)
            }
            _ => style.inherited.underline,
        };
    }
    if let Some(value) = value(winners, PropertyId::LineHeight) {
        style.inherited.line_height = match value {
            CssValue::Number(multiplier) => style.inherited.font_size * multiplier,
            CssValue::Length(length) => resolve_length(length, style.inherited.font_size, root_font_size)
                .unwrap_or(style.inherited.line_height),
            CssValue::Keyword(Keyword::Normal | Keyword::Initial) => style.inherited.font_size * 1.4,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => parent
                .map_or(initial.line_height, |p| p.inherited.line_height),
            _ => style.inherited.line_height,
        };
    }
    if let Some(value) = value(winners, PropertyId::Display) {
        style.reset.display = match value {
            CssValue::Keyword(Keyword::Block) => Display::Block,
            CssValue::Keyword(Keyword::Inline | Keyword::Initial) => Display::Inline,
            CssValue::Keyword(Keyword::InlineBlock) => Display::InlineBlock,
            CssValue::Keyword(Keyword::None) => Display::None,
            CssValue::Keyword(Keyword::Inherit) => {
                parent.map_or(Display::Inline, |p| p.reset.display)
            }
            CssValue::Keyword(Keyword::Unset) => Display::Inline,
            _ => style.reset.display,
        };
    }

    if let Some(value) = value(winners, PropertyId::TextAlign) {
        style.inherited.text_align = match value {
            CssValue::Keyword(Keyword::Left | Keyword::Initial) => TextAlign::Left,
            CssValue::Keyword(Keyword::Center) => TextAlign::Center,
            CssValue::Keyword(Keyword::Right) => TextAlign::Right,
            CssValue::Keyword(Keyword::Inherit | Keyword::Unset) => {
                parent.map_or(TextAlign::Left, |p| p.inherited.text_align)
            }
            _ => style.inherited.text_align,
        };
    }

    apply_size(
        &mut style.reset.width,
        PropertyId::Width,
        parent.and_then(|p| p.reset.width),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_size(
        &mut style.reset.max_width,
        PropertyId::MaxWidth,
        parent.and_then(|p| p.reset.max_width),
        style.inherited.font_size,
        root_font_size,
        winners,
    );

    apply_margin(
        &mut style.reset.margin_top,
        PropertyId::MarginTop,
        parent.map(|p| p.reset.margin_top),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_margin(
        &mut style.reset.margin_right,
        PropertyId::MarginRight,
        parent.map(|p| p.reset.margin_right),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_margin(
        &mut style.reset.margin_bottom,
        PropertyId::MarginBottom,
        parent.map(|p| p.reset.margin_bottom),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_margin(
        &mut style.reset.margin_left,
        PropertyId::MarginLeft,
        parent.map(|p| p.reset.margin_left),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    style.reset.margin_left_auto = matches!(value(winners, PropertyId::MarginLeft), Some(CssValue::Keyword(Keyword::Auto)));
    style.reset.margin_right_auto = matches!(value(winners, PropertyId::MarginRight), Some(CssValue::Keyword(Keyword::Auto)));
    apply_padding(
        &mut style.reset.padding_top,
        PropertyId::PaddingTop,
        parent.map(|p| p.reset.padding_top),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_padding(
        &mut style.reset.padding_right,
        PropertyId::PaddingRight,
        parent.map(|p| p.reset.padding_right),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_padding(
        &mut style.reset.padding_bottom,
        PropertyId::PaddingBottom,
        parent.map(|p| p.reset.padding_bottom),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
    apply_padding(
        &mut style.reset.padding_left,
        PropertyId::PaddingLeft,
        parent.map(|p| p.reset.padding_left),
        style.inherited.font_size,
        root_font_size,
        winners,
    );
}

fn value(
    winners: &HashMap<PropertyId, crate::css::Declaration>,
    property: PropertyId,
) -> Option<CssValue> {
    winners.get(&property).map(|declaration| declaration.value)
}

fn resolve_font_size(length: Length, parent: Option<&ComputedStyle>, root: f32) -> f32 {
    let parent_size = parent.map_or(Inherited::root_defaults().font_size, |p| {
        p.inherited.font_size
    });
    match length.unit {
        LengthUnit::Px => length.value,
        LengthUnit::Em => length.value * parent_size,
        LengthUnit::Rem => length.value * root,
        LengthUnit::Percent => length.value * parent_size / 100.0,
    }
}

fn resolve_length(length: Length, font_size: f32, root: f32) -> Option<f32> {
    Some(match length.unit {
        LengthUnit::Px => length.value,
        LengthUnit::Em => length.value * font_size,
        LengthUnit::Rem => length.value * root,
        LengthUnit::Percent => length.value * font_size / 100.0,
    })
}

fn apply_margin(
    target: &mut f32,
    property: PropertyId,
    parent: Option<f32>,
    font_size: f32,
    root_font_size: f32,
    winners: &HashMap<PropertyId, crate::css::Declaration>,
) {
    let Some(value) = value(winners, property) else { return };
    *target = match value {
        CssValue::Length(length) => {
            // Percentage margins need the containing-block width and are
            // therefore deferred until the box-model milestone.
            if length.unit == LengthUnit::Percent {
                return;
            }
            resolve_length(length, font_size, root_font_size).unwrap_or(*target)
        }
        CssValue::Keyword(Keyword::Inherit) => parent.unwrap_or(0.0),
        CssValue::Keyword(Keyword::Initial | Keyword::Unset) => 0.0,
        _ => *target,
    };
}

fn apply_padding(
    target: &mut f32,
    property: PropertyId,
    parent: Option<f32>,
    font_size: f32,
    root_font_size: f32,
    winners: &HashMap<PropertyId, crate::css::Declaration>,
) {
    let Some(value) = value(winners, property) else { return };
    *target = match value {
        CssValue::Length(length) if length.unit != LengthUnit::Percent => {
            resolve_length(length, font_size, root_font_size).unwrap_or(*target)
        }
        CssValue::Keyword(Keyword::Inherit) => parent.unwrap_or(0.0),
        CssValue::Keyword(Keyword::Initial | Keyword::Unset) => 0.0,
        _ => *target,
    };
}

fn apply_size(
    target: &mut Option<f32>,
    property: PropertyId,
    parent: Option<f32>,
    font_size: f32,
    root_font_size: f32,
    winners: &HashMap<PropertyId, crate::css::Declaration>,
) {
    let Some(value) = value(winners, property) else { return };
    *target = match value {
        CssValue::Length(length) if length.unit != LengthUnit::Percent => {
            resolve_length(length, font_size, root_font_size)
        }
        CssValue::Keyword(Keyword::Inherit) => parent,
        CssValue::Keyword(Keyword::Initial | Keyword::Unset)
            | CssValue::Keyword(Keyword::Auto | Keyword::None) => None,
        _ => *target,
    };
}
