use std::collections::HashMap;

use crate::parse::dom::{Dom, Tag};

use super::selector::Selector;
use super::stylesheet::Stylesheet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuleRef {
    pub rule: u32,
    pub selector: u16,
}

#[derive(Debug, Default)]
pub struct RuleSet {
    id_rules: HashMap<Vec<u8>, Vec<RuleRef>>,
    class_rules: HashMap<Vec<u8>, Vec<RuleRef>>,
    tag_rules: HashMap<Tag, Vec<RuleRef>>,
    universal_rules: Vec<RuleRef>,
}

impl RuleSet {
    pub fn compile(stylesheet: &Stylesheet) -> Self {
        let mut out = Self::default();
        for (rule_id, rule) in stylesheet.rules.iter().enumerate() {
            for (selector_id, selector) in rule.selectors.iter().enumerate() {
                let reference = RuleRef {
                    rule: rule_id as u32,
                    selector: selector_id as u16,
                };
                let rightmost = selector.rightmost();
                if let Some(id) = &rightmost.id {
                    out.id_rules.entry(id.clone()).or_default().push(reference);
                } else if let Some(class) = rightmost.classes.first() {
                    out.class_rules
                        .entry(class.clone())
                        .or_default()
                        .push(reference);
                } else if let Some(tag) = &rightmost.tag {
                    out.tag_rules
                        .entry(tag.clone())
                        .or_default()
                        .push(reference);
                } else {
                    out.universal_rules.push(reference);
                }
            }
        }
        out
    }

    pub fn matching_rules(&self, stylesheet: &Stylesheet, dom: &Dom, node: u32) -> Vec<RuleRef> {
        if matches!(dom.tags[node as usize], Tag::Root | Tag::Text) {
            return Vec::new();
        }
        let mut candidates = Vec::new();
        if let Some(id) = dom.attr(node, b"id")
            && let Some(rules) = self.id_rules.get(id)
        {
            candidates.extend_from_slice(rules);
        }
        if let Some(classes) = dom.attr(node, b"class") {
            for class in classes
                .split(u8::is_ascii_whitespace)
                .filter(|part| !part.is_empty())
            {
                if let Some(rules) = self.class_rules.get(class) {
                    candidates.extend_from_slice(rules);
                }
            }
        }
        if let Some(rules) = self.tag_rules.get(&dom.tags[node as usize]) {
            candidates.extend_from_slice(rules);
        }
        candidates.extend_from_slice(&self.universal_rules);
        candidates.sort_unstable();
        candidates.dedup();
        candidates.retain(|reference| selector(stylesheet, *reference).matches(dom, node));
        candidates
    }
}

fn selector(stylesheet: &Stylesheet, reference: RuleRef) -> &Selector {
    &stylesheet.rules[reference.rule as usize].selectors[reference.selector as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::stylesheet::parse_stylesheet;
    use crate::parse;

    #[test]
    fn indexes_by_the_rightmost_strongest_key_and_filters_matches() {
        let sheet = parse_stylesheet(
            b"* { color: black } p { color: red } .note { color: blue } #lead { color: white } main > .note { font-size: 2em }",
        );
        let rules = RuleSet::compile(&sheet);
        let (dom, diagnostics) = parse::parse(b"<main><p id='lead' class='note note'>x</p></main>");
        assert!(diagnostics.is_empty());
        let paragraph = dom
            .iter_preorder()
            .find(|&id| dom.tags[id as usize] == Tag::P)
            .unwrap();
        let matched = rules.matching_rules(&sheet, &dom, paragraph);
        assert_eq!(matched.len(), 5);
    }
}
