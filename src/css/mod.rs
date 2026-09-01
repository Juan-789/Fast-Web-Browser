//! CSS engine boundary.
//!
//! Parsing, rule indexing, selector matching and cascading live under this
//! module. Stylesheet discovery borrows retained `<style>` bytes without a
//! copy; syntax modules turn those bytes into compact typed declarations.

pub mod cascade;
pub mod parser;
pub mod properties;
pub mod rule_set;
pub mod selector;
pub mod stylesheet;
pub mod token;
pub mod values;

pub use parser::{parse_declaration_list, Declaration};
pub use cascade::AuthorStyleSet;
pub use rule_set::{RuleRef, RuleSet};
pub use selector::{parse_selector_list, Selector, Specificity};
pub use stylesheet::{parse_stylesheet, StyleRule, Stylesheet};

use crate::parse::dom::{Dom, Tag};

#[derive(Clone, Copy, Debug)]
pub struct StyleSheetSource<'a> {
    pub owner_node: u32,
    pub bytes: &'a [u8],
}

pub fn embedded_stylesheets(dom: &Dom) -> impl Iterator<Item = StyleSheetSource<'_>> {
    dom.iter_preorder().filter_map(|node| {
        if dom.tags[node as usize] != Tag::Style {
            return None;
        }

        let bytes = dom
            .children_of(node)
            .find_map(|child| {
                if dom.tags[child as usize] != Tag::Text {
                    return None;
                }
                dom.text_data_of(child).map(|text| dom.text_bytes(text))
            })
            .unwrap_or(b"");
        Some(StyleSheetSource {
            owner_node: node,
            bytes,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    #[test]
    fn discovers_embedded_stylesheets_in_document_order() {
        let (dom, diagnostics) = parse(
            b"<style>a{color:red}</style><p>x</p><style></style><style>b{color:blue}</style>",
        );
        assert!(diagnostics.is_empty());

        let sheets: Vec<_> = embedded_stylesheets(&dom).collect();
        assert_eq!(sheets.len(), 3);
        assert_eq!(sheets[0].bytes, b"a{color:red}");
        assert_eq!(sheets[1].bytes, b"");
        assert_eq!(sheets[2].bytes, b"b{color:blue}");
        assert!(sheets[0].owner_node < sheets[1].owner_node);
        assert!(sheets[1].owner_node < sheets[2].owner_node);
    }
}
