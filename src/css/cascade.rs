use std::collections::HashMap;

use crate::parse::dom::Dom;

use super::properties::PropertyId;
use super::rule_set::RuleSet;
use super::selector::Specificity;
use super::stylesheet::{Stylesheet, parse_stylesheet};
use super::{Declaration, embedded_stylesheets};

struct CompiledStylesheet {
    stylesheet: Stylesheet,
    rules: RuleSet,
}

#[derive(Default)]
pub struct AuthorStyleSet {
    sheets: Vec<CompiledStylesheet>,
}

#[derive(Clone, Copy)]
struct Priority {
    important: bool,
    specificity: Specificity,
    sheet_order: u32,
    rule_order: u32,
    declaration_order: u32,
}

impl Priority {
    fn outranks(self, other: Self) -> bool {
        (
            self.important,
            self.specificity,
            self.sheet_order,
            self.rule_order,
            self.declaration_order,
        ) > (
            other.important,
            other.specificity,
            other.sheet_order,
            other.rule_order,
            other.declaration_order,
        )
    }
}

impl AuthorStyleSet {
    pub fn from_dom(dom: &Dom) -> Self {
        Self::from_sources(embedded_stylesheets(dom).map(|source| source.bytes))
    }

    pub fn from_sources<'a>(sources: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let sheets = sources
            .into_iter()
            .map(|source| {
                let stylesheet = parse_stylesheet(source);
                let rules = RuleSet::compile(&stylesheet);
                CompiledStylesheet { stylesheet, rules }
            })
            .collect();
        Self { sheets }
    }

    pub fn winning_declarations(&self, dom: &Dom, node: u32) -> HashMap<PropertyId, Declaration> {
        let mut winners: HashMap<PropertyId, (Priority, Declaration)> = HashMap::new();
        for (sheet_order, compiled) in self.sheets.iter().enumerate() {
            for reference in compiled
                .rules
                .matching_rules(&compiled.stylesheet, dom, node)
            {
                let rule = &compiled.stylesheet.rules[reference.rule as usize];
                let specificity = rule.selectors[reference.selector as usize].specificity;
                for declaration in &rule.declarations {
                    let priority = Priority {
                        important: declaration.important,
                        specificity,
                        sheet_order: sheet_order as u32,
                        rule_order: rule.source_order,
                        declaration_order: declaration.source_order,
                    };
                    let replace = winners
                        .get(&declaration.property)
                        .is_none_or(|(current, _)| priority.outranks(*current));
                    if replace {
                        winners.insert(declaration.property, (priority, *declaration));
                    }
                }
            }
        }
        winners
            .into_iter()
            .map(|(property, (_, declaration))| (property, declaration))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::values::{Color, CssValue};
    use crate::parse;
    use crate::parse::dom::Tag;

    #[test]
    fn importance_specificity_and_source_order_choose_the_winner() {
        let (dom, diagnostics) = parse::parse(
            b"<style>p {color:red} .note {color:blue} #lead {color:white} p {color:green !important} #lead {color:red}</style><p id='lead' class='note'>x</p>",
        );
        assert!(diagnostics.is_empty());
        let node = dom
            .iter_preorder()
            .find(|&id| dom.tags[id as usize] == Tag::P)
            .unwrap();
        let winners = AuthorStyleSet::from_dom(&dom).winning_declarations(&dom, node);
        assert_eq!(
            winners[&PropertyId::Color].value,
            CssValue::Color(Color(0xFF008000))
        );
    }

    #[test]
    fn later_equal_specificity_rule_wins() {
        let (dom, diagnostics) = parse::parse(
            b"<style>p {color:red} p {color:blue}</style><p>x</p>",
        );
        assert!(diagnostics.is_empty());
        let node = dom
            .iter_preorder()
            .find(|&id| dom.tags[id as usize] == Tag::P)
            .unwrap();
        let winners = AuthorStyleSet::from_dom(&dom).winning_declarations(&dom, node);
        assert_eq!(
            winners[&PropertyId::Color].value,
            CssValue::Color(Color(0xFF0000FF))
        );
    }
}
