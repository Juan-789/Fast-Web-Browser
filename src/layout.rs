// ============================================================
//  macondo — layout
//  Dom -> DisplayList. Pure geometry in document space: no scroll,
//  no viewport offset, no pixels. Paint applies both later.
// ============================================================
use crate::parse::dom::{Dom, Tag};
use crate::style;
use crate::text::Text;
use crate::theme;

pub struct TextRun {
    pub x:         i32,
    pub y:         i32,     // document-space baseline
    pub text:      String,
    pub width:     i32,
    pub font_size: f32,
    pub color:     u32,
    pub underline: bool,
    pub link:      Option<String>,
}

pub struct DisplayList {
    pub runs: Vec<TextRun>,
}

pub fn layout(dom: &Dom, viewport_w: usize, text: &Text) -> DisplayList {
    let margin_x = 40i32;
    let mut cursor_x = margin_x;
    let mut cursor_y = 20i32;
    let mut runs = Vec::new();

    for node_id in dom.iter_preorder() {
        let tag = &dom.tags[node_id as usize];
        let style = style::style_for(tag);

        if (style.is_block || matches!(tag, Tag::Br)) && cursor_x > margin_x {
            cursor_x = margin_x;
            cursor_y += style.line_height.round() as i32;
        }
        for span in dom.text_data_of(node_id) {
            let bytes = dom.text_bytes(span);
            let s = std::str::from_utf8(bytes).unwrap_or("?");
            let color = span.color.unwrap_or(if span.bold { theme::TEXT_COLOR } else { theme::DIM_COLOR });

            for word in s.split_whitespace() {
                let w = text.measure(word, style.font_size) as i32;
                if cursor_x + w + 6 > viewport_w as i32 - margin_x && cursor_x > margin_x {
                    cursor_x = margin_x;
                    cursor_y += style.line_height as i32;
                }

                runs.push(TextRun {
                    x: cursor_x,
                    y: cursor_y,
                    text: word.to_string(),
                    width: w,
                    font_size: style.font_size,
                    color,
                    underline: span.underline,
                    link: if span.link.is_empty() { None } else { Some(span.link.clone()) },
                });

                cursor_x += w + 6; // 6px word gap
            }
        }
        if style.is_block {
            cursor_y += style.margin_bottom.round() as i32;
        }

        // cursor_y += style.margin_bottom;

    }

    DisplayList { runs }
}
