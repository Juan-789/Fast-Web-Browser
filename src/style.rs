// ============================================================
//  macondo — style
//  Tag -> Style. The only place a tag's visual defaults are decided.
// ============================================================
use crate::parse::dom::Tag;
use crate::theme;

#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub font_size:   f32,
    pub line_height: f32,
    pub color:       u32,
    pub bold:        bool,
    pub is_block:    bool,
}

pub fn style_for(tag: &Tag) -> Style {
    let font_size = match tag {
        Tag::H1 => 28.0,
        Tag::H2 => 22.0,
        Tag::H3 => 18.0,
        _       => 16.0,
    };
    let bold = matches!(tag, Tag::B | Tag::Strong | Tag::H1 | Tag::H2 | Tag::H3);
    let is_block = matches!(tag,
        Tag::P | Tag::Div | Tag::H1 | Tag::H2 | Tag::H3 |
        Tag::Ul | Tag::Ol | Tag::Li | Tag::Body
    );

    Style {
        font_size,
        line_height: font_size * 1.4,
        color: theme::TEXT_COLOR,
        bold,
        is_block,
    }
}
