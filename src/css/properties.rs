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
    Margin,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    PaddingLeft,
    Padding,
    Width,
    MaxWidth,
    TextAlign,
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
        } else if name.eq_ignore_ascii_case(b"text-decoration") {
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
        } else if name.eq_ignore_ascii_case(b"margin") {
            Some(Self::Margin)
        } else if name.eq_ignore_ascii_case(b"padding-top") {
            Some(Self::PaddingTop)
        } else if name.eq_ignore_ascii_case(b"padding-right") {
            Some(Self::PaddingRight)
        } else if name.eq_ignore_ascii_case(b"padding-bottom") {
            Some(Self::PaddingBottom)
        } else if name.eq_ignore_ascii_case(b"padding-left") {
            Some(Self::PaddingLeft)
        } else if name.eq_ignore_ascii_case(b"padding") {
            Some(Self::Padding)
        } else if name.eq_ignore_ascii_case(b"width") {
            Some(Self::Width)
        } else if name.eq_ignore_ascii_case(b"max-width") {
            Some(Self::MaxWidth)
        } else if name.eq_ignore_ascii_case(b"text-align") {
            Some(Self::TextAlign)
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
                | Self::Margin
                | Self::PaddingTop
                | Self::PaddingRight
                | Self::PaddingBottom
                | Self::PaddingLeft
                | Self::Padding
                | Self::Width
                | Self::MaxWidth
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
                Keyword::None | Keyword::Block | Keyword::Inline | Keyword::InlineBlock
            ) | (Self::FontWeight, Keyword::Normal | Keyword::Bold)
                | (Self::FontStyle, Keyword::Normal | Keyword::Italic)
                | (Self::TextDecorationLine, Keyword::None | Keyword::Underline)
                | (Self::LineHeight, Keyword::Normal)
                | (Self::Margin, Keyword::Auto)
                | (Self::MarginTop, Keyword::Auto)
                | (Self::MarginRight, Keyword::Auto)
                | (Self::MarginBottom, Keyword::Auto)
                | (Self::MarginLeft, Keyword::Auto)
                | (Self::Width, Keyword::Auto)
                | (Self::MaxWidth, Keyword::None)
                | (Self::TextAlign, Keyword::Left | Keyword::Right | Keyword::Center)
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
