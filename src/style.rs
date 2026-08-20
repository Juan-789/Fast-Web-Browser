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
    // pub margin:      f32,
    pub margin_top:      f32,
    pub margin_bottom:      f32,
    // pub margin_left:      f32,
    // pub margin_right:      f32,

}

pub fn style_for(tag: &Tag) -> Style {
    let (font_size, margin): (f32, f32) = match tag {
        Tag::H1 => (32.0, 0.67*32.0 as f32),    //just in case ig
        Tag::H2 => (24.0, 0.83*22.0 as f32),
        Tag::H3 => (18.72, 18.0 as f32),
        _       => (16.0, 1.33*16.0 as f32),
    };
    let bold = matches!(tag, Tag::B | Tag::Strong | Tag::H1 | Tag::H2 | Tag::H3);
    let is_block = matches!(tag,
        Tag::P | Tag::Div | Tag::H1 | Tag::H2 | Tag::H3 |
        Tag::Ul | Tag::Ol | Tag::Li | Tag::Body
    );
    let margin_t= margin.clone();

    Style {
        font_size,
        line_height: font_size * 1.4,
        color: theme::TEXT_COLOR,
        bold,
        is_block,
        margin_top: margin_t,
        margin_bottom: margin,
    }
}


// pub fn apply_tag_defaults(tag: &Tag) -> Style {
//     match tag {
//         Tag::H1 => {
//             Style {

//             }
//         }
//         _ => {}
//     }
// }