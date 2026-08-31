use super::parser::{parse_declaration_list, Declaration};
use super::selector::{parse_selector_list, Selector};
use super::token::{tokenize, TokenKind};

#[derive(Clone, Debug, PartialEq)]
pub struct StyleRule {
    pub selectors: Vec<Selector>,
    pub declarations: Vec<Declaration>,
    pub source_order: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stylesheet {
    pub rules: Vec<StyleRule>,
}

pub fn parse_stylesheet(source: &[u8]) -> Stylesheet {
    let tokens = tokenize(source);
    let mut rules = Vec::new();
    let mut token_index = 0;
    let mut rule_start = 0;

    while token_index < tokens.len() {
        let Some(open_offset) = tokens[token_index..]
            .iter()
            .position(|token| token.kind == TokenKind::OpenCurly)
        else {
            break;
        };
        let open_index = token_index + open_offset;
        let Some(close_offset) = tokens[open_index + 1..]
            .iter()
            .position(|token| token.kind == TokenKind::CloseCurly)
        else {
            break;
        };
        let close_index = open_index + 1 + close_offset;
        let selector_end = tokens[open_index].start as usize;
        let block_start = tokens[open_index].end as usize;
        let block_end = tokens[close_index].start as usize;

        let selectors = parse_selector_list(&source[rule_start..selector_end]);
        let declarations = parse_declaration_list(&source[block_start..block_end]);
        if !selectors.is_empty() && !declarations.is_empty() {
            rules.push(StyleRule {
                selectors,
                declarations,
                source_order: rules.len() as u32,
            });
        }
        rule_start = tokens[close_index].end as usize;
        token_index = close_index + 1;
    }
    Stylesheet { rules }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::properties::PropertyId;

    #[test]
    fn parses_rules_and_selector_lists_in_source_order() {
        let sheet = parse_stylesheet(
            b"h1, h2 { color: red; broken: value } /* gap */ .note { margin-left: 2em }",
        );
        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(sheet.rules[0].selectors.len(), 2);
        assert_eq!(sheet.rules[0].declarations.len(), 1);
        assert_eq!(sheet.rules[1].source_order, 1);
        assert_eq!(
            sheet.rules[1].declarations[0].property,
            PropertyId::MarginLeft
        );
    }
}
