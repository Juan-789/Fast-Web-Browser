use super::properties::PropertyId;
use super::token::{tokenize, Token, TokenKind};
use super::values::{
    argb, parse_hex_color, parse_keyword, parse_named_color, Color, CssValue, Keyword, Length,
    LengthUnit,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Declaration {
    pub property: PropertyId,
    pub value: CssValue,
    pub important: bool,
    pub source_order: u32,
}

pub fn parse_declaration_list(source: &[u8]) -> Vec<Declaration> {
    let tokens = tokenize(source);
    let mut declarations = Vec::new();
    let mut start = 0;
    let mut order = 0;
    for end in 0..=tokens.len() {
        if end != tokens.len() && tokens[end].kind != TokenKind::Semicolon {
            continue;
        }
        if let Some(parsed) = parse_one(source, &tokens[start..end], order) {
            declarations.extend(parsed);
            order += 1;
        }
        start = end + 1;
    }
    declarations
}

fn parse_one(source: &[u8], raw: &[Token], source_order: u32) -> Option<Vec<Declaration>> {
    let tokens: Vec<Token> = raw
        .iter()
        .copied()
        .filter(|t| t.kind != TokenKind::Whitespace)
        .collect();
    let colon = tokens.iter().position(|t| t.kind == TokenKind::Colon)?;
    if colon != 1 || tokens[0].kind != TokenKind::Ident {
        return None;
    }
    let property = PropertyId::parse(tokens[0].bytes(source))?;
    let mut value_tokens = &tokens[colon + 1..];
    if value_tokens.is_empty() {
        return None;
    }

    let important = value_tokens.len() >= 2
        && value_tokens[value_tokens.len() - 2].kind == TokenKind::Delim(b'!')
        && value_tokens[value_tokens.len() - 1].kind == TokenKind::Ident
        && value_tokens[value_tokens.len() - 1]
            .bytes(source)
            .eq_ignore_ascii_case(b"important");
    if important {
        value_tokens = &value_tokens[..value_tokens.len() - 2];
    }
    if matches!(property, PropertyId::Margin | PropertyId::Padding) {
        let values = parse_box_values(source, property, value_tokens)?;
        let properties = match property {
            PropertyId::Margin => [
                PropertyId::MarginTop,
                PropertyId::MarginRight,
                PropertyId::MarginBottom,
                PropertyId::MarginLeft,
            ],
            PropertyId::Padding => [
                PropertyId::PaddingTop,
                PropertyId::PaddingRight,
                PropertyId::PaddingBottom,
                PropertyId::PaddingLeft,
            ],
            _ => unreachable!(),
        };
        return Some(properties.into_iter().zip(values).map(|(property, value)| Declaration {
            property, value, important, source_order,
        }).collect());
    }
    let value = parse_value(source, property, value_tokens)?;
    Some(vec![Declaration { property, value, important, source_order }])
}

fn parse_box_values(source: &[u8], property: PropertyId, tokens: &[Token]) -> Option<[CssValue; 4]> {
    let values: Vec<CssValue> = tokens.iter().copied().map(|token| {
        if property == PropertyId::Margin
            && token.kind == TokenKind::Ident
            && token.bytes(source).eq_ignore_ascii_case(b"auto")
        {
            Some(CssValue::Keyword(Keyword::Auto))
        } else {
            parse_length(source, token).map(CssValue::Length)
        }
    }).collect::<Option<_>>()?;
    match values.as_slice() {
        [all] => Some([*all; 4]),
        [vertical, horizontal] => Some([*vertical, *horizontal, *vertical, *horizontal]),
        [top, horizontal, bottom] => Some([*top, *horizontal, *bottom, *horizontal]),
        [top, right, bottom, left] => Some([*top, *right, *bottom, *left]),
        _ => None,
    }
}

fn parse_value(source: &[u8], property: PropertyId, tokens: &[Token]) -> Option<CssValue> {
    if tokens.len() == 1 && tokens[0].kind == TokenKind::Ident {
        let bytes = tokens[0].bytes(source);
        if let Some(keyword) = parse_keyword(bytes) {
            return property
                .accepts_keyword(keyword)
                .then_some(CssValue::Keyword(keyword));
        }
        if property.accepts_color() {
            return parse_named_color(bytes).map(CssValue::Color);
        }
    }
    if property.accepts_color() {
        if tokens.len() == 1 && tokens[0].kind == TokenKind::Hash {
            return parse_hex_color(tokens[0].bytes(source)).map(CssValue::Color);
        }
        if let Some(color) = parse_rgb(source, tokens) {
            return Some(CssValue::Color(color));
        }
        return None;
    }
    if property.accepts_length() && tokens.len() == 1 {
        if let TokenKind::Number(value) = tokens[0].kind {
            if property == PropertyId::LineHeight {
                return (value >= 0.0).then_some(CssValue::Number(value));
            }
        }
        let length = parse_length(source, tokens[0])?;
        if matches!(property, PropertyId::FontSize | PropertyId::LineHeight) && length.value < 0.0 {
            return None;
        }
        return Some(CssValue::Length(length));
    }
    None
}

fn parse_length(source: &[u8], token: Token) -> Option<Length> {
    match token.kind {
        TokenKind::Number(value) if value == 0.0 => Some(Length {
            value,
            unit: LengthUnit::Px,
        }),
        TokenKind::Percentage(value) => Some(Length {
            value,
            unit: LengthUnit::Percent,
        }),
        TokenKind::Dimension(value) => {
            let bytes = token.bytes(source);
            let unit_start = bytes.iter().position(|b| b.is_ascii_alphabetic())?;
            let unit = &bytes[unit_start..];
            let unit = if unit.eq_ignore_ascii_case(b"px") {
                LengthUnit::Px
            } else if unit.eq_ignore_ascii_case(b"em") {
                LengthUnit::Em
            } else if unit.eq_ignore_ascii_case(b"rem") {
                LengthUnit::Rem
            } else {
                return None;
            };
            Some(Length { value, unit })
        }
        _ => None,
    }
}

fn parse_rgb(source: &[u8], tokens: &[Token]) -> Option<Color> {
    if tokens.len() != 8
        || tokens[0].kind != TokenKind::Ident
        || !tokens[0].bytes(source).eq_ignore_ascii_case(b"rgb")
        || tokens[1].kind != TokenKind::OpenParen
        || tokens[3].kind != TokenKind::Comma
        || tokens[5].kind != TokenKind::Comma
        || tokens[7].kind != TokenKind::CloseParen
    {
        return None;
    }
    let channel = |token: Token| match token.kind {
        TokenKind::Number(value) if (0.0..=255.0).contains(&value) => Some(value.round() as u8),
        _ => None,
    };
    Some(Color(argb(
        channel(tokens[2])?,
        channel(tokens[4])?,
        channel(tokens[6])?,
        255,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typed_declarations_and_important() {
        let declarations = parse_declaration_list(
            b"color: rgb(12, 34, 56); margin-left: 1.5em !important; font-size: 120%; line-height: 1.4",
        );
        assert_eq!(declarations.len(), 4);
        assert_eq!(declarations[0].value, CssValue::Color(Color(0xFF0C2238)));
        assert_eq!(
            declarations[1].value,
            CssValue::Length(Length {
                value: 1.5,
                unit: LengthUnit::Em
            })
        );
        assert!(declarations[1].important);
        assert_eq!(
            declarations[2].value,
            CssValue::Length(Length {
                value: 120.0,
                unit: LengthUnit::Percent
            })
        );
        assert_eq!(declarations[3].value, CssValue::Number(1.4));
    }

    #[test]
    fn skips_unknown_and_invalid_declarations() {
        let declarations = parse_declaration_list(
            b"wat: 10px; color: nope; color: block; font-size: -2px; margin-top: 4qu; color: #abc",
        );
        assert_eq!(declarations.len(), 1);
        assert_eq!(declarations[0].value, CssValue::Color(Color(0xFFAABBCC)));
    }
}
