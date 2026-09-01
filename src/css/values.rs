#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssValue {
    Color(Color),
    Length(Length),
    Keyword(Keyword),
    Number(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length {
    pub value: f32,
    pub unit: LengthUnit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit {
    Px,
    Em,
    Rem,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyword {
    Inherit,
    Initial,
    Unset,
    None,
    Block,
    Inline,
    Normal,
    Bold,
    Italic,
    Underline,
    Auto,
    Left,
    Right,
    Center,
    InlineBlock,
}

pub fn parse_hex_color(bytes: &[u8]) -> Option<Color> {
    let hex = bytes.strip_prefix(b"#")?;
    let (r, g, b) = match hex.len() {
        3 => (
            nibble(hex[0])? * 17,
            nibble(hex[1])? * 17,
            nibble(hex[2])? * 17,
        ),
        6 => (pair(&hex[0..2])?, pair(&hex[2..4])?, pair(&hex[4..6])?),
        _ => return None,
    };
    Some(Color(argb(r, g, b, 255)))
}

pub fn parse_named_color(bytes: &[u8]) -> Option<Color> {
    let color = if bytes.eq_ignore_ascii_case(b"black") {
        0xFF000000
    } else if bytes.eq_ignore_ascii_case(b"white") {
        0xFFFFFFFF
    } else if bytes.eq_ignore_ascii_case(b"red") {
        0xFFFF0000
    } else if bytes.eq_ignore_ascii_case(b"green") {
        0xFF008000
    } else if bytes.eq_ignore_ascii_case(b"blue") {
        0xFF0000FF
    } else if bytes.eq_ignore_ascii_case(b"gray") || bytes.eq_ignore_ascii_case(b"grey") {
        0xFF808080
    } else if bytes.eq_ignore_ascii_case(b"yellow") {
        0xFFFFFF00
    } else if bytes.eq_ignore_ascii_case(b"transparent") {
        0x00000000
    } else {
        return None;
    };
    Some(Color(color))
}

pub fn argb(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

fn nibble(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|n| n as u8)
}
fn pair(bytes: &[u8]) -> Option<u8> {
    Some(nibble(bytes[0])? * 16 + nibble(bytes[1])?)
}

pub fn parse_keyword(bytes: &[u8]) -> Option<Keyword> {
    [
        (b"inherit".as_slice(), Keyword::Inherit),
        (b"initial", Keyword::Initial),
        (b"unset", Keyword::Unset),
        (b"none", Keyword::None),
        (b"block", Keyword::Block),
        (b"inline", Keyword::Inline),
        (b"normal", Keyword::Normal),
        (b"bold", Keyword::Bold),
        (b"italic", Keyword::Italic),
        (b"underline", Keyword::Underline),
        (b"auto", Keyword::Auto),
        (b"left", Keyword::Left),
        (b"right", Keyword::Right),
        (b"center", Keyword::Center),
        (b"inline-block", Keyword::InlineBlock),
    ]
    .into_iter()
    .find(|(name, _)| bytes.eq_ignore_ascii_case(name))
    .map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_named_colors() {
        assert_eq!(parse_hex_color(b"#3af"), Some(Color(0xFF33AAFF)));
        assert_eq!(parse_hex_color(b"#12FE09"), Some(Color(0xFF12FE09)));
        assert_eq!(parse_named_color(b"transparent"), Some(Color(0)));
        assert_eq!(parse_hex_color(b"#nope"), None);
    }
}
