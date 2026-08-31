#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropertyId {
    Color,
    BackgroundColor,
    FontSize,
    FontWeight,
    FontStyle,
    TextDecorationLine,
    LineHeight,
    Display,
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
}

impl PropertyId {
    pub fn parse(name: &[u8]) -> Option<Self> {
        if name.eq_ignore_ascii_case(b"color") {
            Some(Self::Color)
        } else if name.eq_ignore_ascii_case(b"background-color") {
            Some(Self::BackgroundColor)
        } else if name.eq_ignore_ascii_case(b"font-size") {
            Some(Self::FontSize)
        } else if name.eq_ignore_ascii_case(b"font-weight") {
            Some(Self::FontWeight)
        } else if name.eq_ignore_ascii_case(b"font-style") {
            Some(Self::FontStyle)
        } else if name.eq_ignore_ascii_case(b"text-decoration-line") {
            Some(Self::TextDecorationLine)
        } else if name.eq_ignore_ascii_case(b"line-height") {
            Some(Self::LineHeight)
        } else if name.eq_ignore_ascii_case(b"display") {
            Some(Self::Display)
        } else if name.eq_ignore_ascii_case(b"margin-top") {
            Some(Self::MarginTop)
        } else if name.eq_ignore_ascii_case(b"margin-right") {
            Some(Self::MarginRight)
        } else if name.eq_ignore_ascii_case(b"margin-bottom") {
            Some(Self::MarginBottom)
        } else if name.eq_ignore_ascii_case(b"margin-left") {
            Some(Self::MarginLeft)
        } else {
            None
        }
    }

    pub fn accepts_color(self) -> bool {
        matches!(self, Self::Color | Self::BackgroundColor)
    }

    pub fn accepts_length(self) -> bool {
        matches!(
            self,
            Self::FontSize
                | Self::LineHeight
                | Self::MarginTop
                | Self::MarginRight
                | Self::MarginBottom
                | Self::MarginLeft
        )
    }

    pub fn accepts_keyword(self, keyword: Keyword) -> bool {
        if matches!(
            keyword,
            Keyword::Inherit | Keyword::Initial | Keyword::Unset
        ) {
            return true;
        }
        matches!(
            (self, keyword),
            (
                Self::Display,
                Keyword::None | Keyword::Block | Keyword::Inline
            ) | (Self::FontWeight, Keyword::Normal | Keyword::Bold)
                | (Self::FontStyle, Keyword::Normal | Keyword::Italic)
                | (Self::TextDecorationLine, Keyword::None | Keyword::Underline)
                | (Self::LineHeight, Keyword::Normal)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_properties() {
        assert_eq!(
            PropertyId::parse(b"margin-left"),
            Some(PropertyId::MarginLeft)
        );
        assert_eq!(PropertyId::parse(b"unknown"), None);
    }
}
use super::values::Keyword;
