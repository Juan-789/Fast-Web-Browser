use crate::parse::dom::{Dom, Tag, NULL};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity {
    pub ids: u16,
    pub classes: u16,
    pub types: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompoundSelector {
    pub tag: Option<Tag>,
    pub id: Option<Vec<u8>>,
    pub classes: Vec<Vec<u8>>,
    pub universal: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selector {
    /// Rightmost compound first, matching Blink's right-to-left checking.
    pub compounds: Vec<CompoundSelector>,
    /// `combinators[i]` connects compound `i` to compound `i + 1`.
    pub combinators: Vec<Combinator>,
    pub specificity: Specificity,
}

impl Selector {
    pub fn matches(&self, dom: &Dom, node: u32) -> bool {
        self.matches_from(dom, node, 0)
    }

    pub fn rightmost(&self) -> &CompoundSelector {
        &self.compounds[0]
    }

    fn matches_from(&self, dom: &Dom, node: u32, index: usize) -> bool {
        if !matches_compound(&self.compounds[index], dom, node) {
            return false;
        }
        if index + 1 == self.compounds.len() {
            return true;
        }

        match self.combinators[index] {
            Combinator::Child => {
                let parent = dom.parents[node as usize];
                parent != NULL && self.matches_from(dom, parent, index + 1)
            }
            Combinator::Descendant => {
                let mut ancestor = dom.parents[node as usize];
                while ancestor != NULL {
                    if self.matches_from(dom, ancestor, index + 1) {
                        return true;
                    }
                    ancestor = dom.parents[ancestor as usize];
                }
                false
            }
        }
    }
}

pub fn parse_selector_list(source: &[u8]) -> Vec<Selector> {
    split_selector_list(source)
        .into_iter()
        .filter_map(parse_selector)
        .collect()
}

fn parse_selector(source: &[u8]) -> Option<Selector> {
    let mut parser = SelectorParser { source, pos: 0 };
    parser.skip_trivia();
    let mut compounds = vec![parser.compound()?];
    let mut combinators = Vec::new();

    loop {
        let had_space = parser.skip_trivia();
        if parser.eof() {
            break;
        }
        let combinator = if parser.peek() == Some(b'>') {
            parser.pos += 1;
            parser.skip_trivia();
            Combinator::Child
        } else if had_space {
            Combinator::Descendant
        } else {
            return None;
        };
        combinators.push(combinator);
        compounds.push(parser.compound()?);
    }

    let mut specificity = Specificity::default();
    for compound in &compounds {
        specificity.ids = specificity.ids.saturating_add(compound.id.is_some() as u16);
        specificity.classes = specificity
            .classes
            .saturating_add(compound.classes.len().min(u16::MAX as usize) as u16);
        specificity.types = specificity
            .types
            .saturating_add(compound.tag.is_some() as u16);
    }
    compounds.reverse();
    combinators.reverse();
    Some(Selector {
        compounds,
        combinators,
        specificity,
    })
}

struct SelectorParser<'a> {
    source: &'a [u8],
    pos: usize,
}

impl SelectorParser<'_> {
    fn compound(&mut self) -> Option<CompoundSelector> {
        let mut out = CompoundSelector::default();
        if self.peek() == Some(b'*') {
            out.universal = true;
            self.pos += 1;
        } else if self.peek().is_some_and(is_name_start) {
            let name = self.name()?;
            let lowercase: Vec<u8> = name.iter().map(u8::to_ascii_lowercase).collect();
            out.tag = Some(Tag::from_bytes(&lowercase));
        }

        loop {
            match self.peek() {
                Some(b'#') if out.id.is_none() => {
                    self.pos += 1;
                    out.id = Some(self.name()?.to_vec());
                }
                Some(b'.') => {
                    self.pos += 1;
                    out.classes.push(self.name()?.to_vec());
                }
                _ => break,
            }
        }
        (out.universal || out.tag.is_some() || out.id.is_some() || !out.classes.is_empty())
            .then_some(out)
    }

    fn name(&mut self) -> Option<&[u8]> {
        let start = self.pos;
        if !self.peek().is_some_and(is_name_start) {
            return None;
        }
        self.pos += 1;
        while self.peek().is_some_and(is_name) {
            self.pos += 1;
        }
        Some(&self.source[start..self.pos])
    }

    fn skip_trivia(&mut self) -> bool {
        let start = self.pos;
        loop {
            while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
                self.pos += 1;
            }
            if self.source.get(self.pos..self.pos + 2) != Some(b"/*") {
                break;
            }
            self.pos += 2;
            while self.pos + 1 < self.source.len()
                && self.source.get(self.pos..self.pos + 2) != Some(b"*/")
            {
                self.pos += 1;
            }
            self.pos = (self.pos + 2).min(self.source.len());
        }
        self.pos != start
    }

    fn peek(&self) -> Option<u8> {
        self.source.get(self.pos).copied()
    }

    fn eof(&self) -> bool {
        self.pos == self.source.len()
    }
}

fn matches_compound(selector: &CompoundSelector, dom: &Dom, node: u32) -> bool {
    let tag = &dom.tags[node as usize];
    if matches!(tag, Tag::Root | Tag::Text) {
        return false;
    }
    if selector
        .tag
        .as_ref()
        .is_some_and(|expected| expected != tag)
    {
        return false;
    }
    if selector
        .id
        .as_ref()
        .is_some_and(|expected| dom.attr(node, b"id") != Some(expected.as_slice()))
    {
        return false;
    }
    let classes = dom.attr(node, b"class").unwrap_or(b"");
    selector.classes.iter().all(|expected| {
        classes
            .split(u8::is_ascii_whitespace)
            .any(|actual| actual == expected)
    })
}

fn split_selector_list(source: &[u8]) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut pos = 0;
    while pos < source.len() {
        if source.get(pos..pos + 2) == Some(b"/*") {
            pos += 2;
            while pos + 1 < source.len() && source.get(pos..pos + 2) != Some(b"*/") {
                pos += 1;
            }
            pos = (pos + 2).min(source.len());
        } else if source[pos] == b',' {
            parts.push(trim_ascii(&source[start..pos]));
            start = pos + 1;
            pos += 1;
        } else {
            pos += 1;
        }
    }
    parts.push(trim_ascii(&source[start..]));
    parts
}

fn trim_ascii(mut source: &[u8]) -> &[u8] {
    while source.first().is_some_and(u8::is_ascii_whitespace) {
        source = &source[1..];
    }
    while source.last().is_some_and(u8::is_ascii_whitespace) {
        source = &source[..source.len() - 1];
    }
    source
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'-' || byte >= 0x80
}

fn is_name(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn parses_specificity_and_right_to_left_structure() {
        let selectors = parse_selector_list(b"article > p.note#lead /* comma, ignored */, *");
        assert_eq!(selectors.len(), 2);
        assert_eq!(
            selectors[0].specificity,
            Specificity {
                ids: 1,
                classes: 1,
                types: 2
            }
        );
        assert_eq!(selectors[0].compounds[0].tag, Some(Tag::P));
        assert_eq!(selectors[0].combinators, vec![Combinator::Child]);
    }

    #[test]
    fn matches_compound_child_and_descendant_selectors() {
        let (dom, diagnostics) =
            parse::parse(b"<main id='app'><article><p class='note hot'>x</p></article></main>");
        assert!(diagnostics.is_empty());
        let paragraph = dom
            .iter_preorder()
            .find(|&id| dom.tags[id as usize] == Tag::P)
            .unwrap();
        assert!(parse_selector_list(b"#app p.note")[0].matches(&dom, paragraph));
        assert!(parse_selector_list(b"article > p.hot")[0].matches(&dom, paragraph));
        assert!(!parse_selector_list(b"main > p")[0].matches(&dom, paragraph));
    }
}
