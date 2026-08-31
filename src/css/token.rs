#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TokenKind {
    Ident,
    Hash,
    Number(f32),
    Percentage(f32),
    Dimension(f32),
    String,
    Colon,
    Semicolon,
    Comma,
    OpenCurly,
    CloseCurly,
    OpenParen,
    CloseParen,
    Delim(u8),
    Whitespace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: u32,
    pub end: u32,
}

impl Token {
    pub fn bytes<'a>(&self, source: &'a [u8]) -> &'a [u8] {
        &source[self.start as usize..self.end as usize]
    }
}

pub fn tokenize(source: &[u8]) -> Vec<Token> {
    let mut out = Vec::with_capacity(source.len() / 3);
    let mut i = 0;
    while i < source.len() {
        let start = i;
        let byte = source[i];

        if byte.is_ascii_whitespace() {
            i += 1;
            while i < source.len() && source[i].is_ascii_whitespace() {
                i += 1;
            }
            push(&mut out, TokenKind::Whitespace, start, i);
            continue;
        }
        if source.get(i..i + 2) == Some(b"/*") {
            i += 2;
            while i + 1 < source.len() && source.get(i..i + 2) != Some(b"*/") {
                i += 1;
            }
            i = (i + 2).min(source.len());
            continue;
        }

        let punctuation = match byte {
            b':' => Some(TokenKind::Colon),
            b';' => Some(TokenKind::Semicolon),
            b',' => Some(TokenKind::Comma),
            b'{' => Some(TokenKind::OpenCurly),
            b'}' => Some(TokenKind::CloseCurly),
            b'(' => Some(TokenKind::OpenParen),
            b')' => Some(TokenKind::CloseParen),
            _ => None,
        };
        if let Some(kind) = punctuation {
            i += 1;
            push(&mut out, kind, start, i);
            continue;
        }

        if byte == b'"' || byte == b'\'' {
            let quote = byte;
            i += 1;
            while i < source.len() {
                if source[i] == b'\\' {
                    i = (i + 2).min(source.len());
                    continue;
                }
                if source[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            push(&mut out, TokenKind::String, start, i);
            continue;
        }

        if byte == b'#' && source.get(i + 1).is_some_and(|b| is_name(*b)) {
            i += 1;
            while i < source.len() && is_name(source[i]) {
                i += 1;
            }
            push(&mut out, TokenKind::Hash, start, i);
            continue;
        }

        if starts_number(source, i) {
            let (end, number) = consume_number(source, i);
            i = end;
            if source.get(i) == Some(&b'%') {
                i += 1;
                push(&mut out, TokenKind::Percentage(number), start, i);
            } else if source.get(i).is_some_and(|b| is_name_start(*b)) {
                while i < source.len() && is_name(source[i]) {
                    i += 1;
                }
                push(&mut out, TokenKind::Dimension(number), start, i);
            } else {
                push(&mut out, TokenKind::Number(number), start, i);
            }
            continue;
        }

        if is_name_start(byte)
            || (byte == b'-' && source.get(i + 1).is_some_and(|b| is_name_start(*b)))
        {
            i += 1;
            while i < source.len() && is_name(source[i]) {
                i += 1;
            }
            push(&mut out, TokenKind::Ident, start, i);
            continue;
        }

        i += 1;
        push(&mut out, TokenKind::Delim(byte), start, i);
    }
    out
}

fn push(out: &mut Vec<Token>, kind: TokenKind, start: usize, end: usize) {
    out.push(Token {
        kind,
        start: start as u32,
        end: end as u32,
    });
}

fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}
fn is_name(byte: u8) -> bool {
    is_name_start(byte) || byte.is_ascii_digit() || byte == b'-'
}

fn starts_number(source: &[u8], i: usize) -> bool {
    match source.get(i) {
        Some(b'0'..=b'9') => true,
        Some(b'.') => source.get(i + 1).is_some_and(u8::is_ascii_digit),
        Some(b'+' | b'-') => {
            source.get(i + 1).is_some_and(u8::is_ascii_digit)
                || (source.get(i + 1) == Some(&b'.')
                    && source.get(i + 2).is_some_and(u8::is_ascii_digit))
        }
        _ => false,
    }
}

fn consume_number(source: &[u8], mut i: usize) -> (usize, f32) {
    let start = i;
    if matches!(source.get(i), Some(b'+' | b'-')) {
        i += 1;
    }
    while source.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if source.get(i) == Some(&b'.') && source.get(i + 1).is_some_and(u8::is_ascii_digit) {
        i += 1;
        while source.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    let number = std::str::from_utf8(&source[start..i])
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    (i, number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_values_and_skips_comments() {
        let source = b"color: #abc; margin-left: -1.5em /* x */; width: 25%";
        let tokens = tokenize(source);
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Hash));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Dimension(-1.5)));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Percentage(25.0)));
        assert!(!tokens.iter().any(|t| t.bytes(source) == b"/* x */"));
    }
}
