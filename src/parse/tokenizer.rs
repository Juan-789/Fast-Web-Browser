// ============================================================
//  macondo — tokenizer + parser
//  Hand-rolled. No crates. Strict. Loud on errors.
//  The SIMD indexer is the fast-path scanner.
// ============================================================

use std::collections::HashMap;

use crate::parse::dom::{Dom, NULL, Span, Tag};
use aho_corasick::{AhoCorasick, PatternID};

// ---- Diagnostics -------------------------------------------

#[derive(Debug)]
pub enum ParseError {
    UnclosedTag { tag: Tag, opened_at: Span },
    UnexpectedClose { tag: Tag, at: Span },
    UnknownTag { at: Span },
}

#[derive(Debug)]
pub struct Diagnostic {
    pub error: ParseError,
    pub message: String,
    pub hint: String,
}

impl Diagnostic {
    fn unclosed(tag: Tag, opened_at: Span) -> Self {
        Self {
            message: format!("Unclosed <{:?}> tag", tag),
            hint: format!(
                "opened at line {}, col {} — add a closing tag or check nesting",
                opened_at.line, opened_at.col
            ),
            error: ParseError::UnclosedTag { tag, opened_at },
        }
    }

    fn unexpected_close(tag: Tag, at: Span) -> Self {
        Self {
            message: format!("Unexpected </{:?}> — no matching open tag", tag),
            hint: "Remove this closing tag or add the matching opening tag above it.".into(),
            error: ParseError::UnexpectedClose { tag, at },
        }
    }
}

// ---- SIMD indexer (your code, integrated) ------------------

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn find_char_avx2(character: u8, file: &[u8]) -> Vec<usize> {
    use std::arch::x86_64::*;
    let mut indices = Vec::with_capacity(file.len() / 64);
    let mut offset = 0;

    while offset + 32 <= file.len() {
        let chunk = _mm256_loadu_si256(file.as_ptr().add(offset) as *const __m256i);
        let needle = _mm256_set1_epi8(character as i8);
        let matches = _mm256_cmpeq_epi8(chunk, needle);
        let mut mask = _mm256_movemask_epi8(matches) as u32;

        while mask != 0 {
            let bit = _tzcnt_u32(mask) as usize;
            indices.push(offset + bit);
            mask &= mask - 1;
        }
        offset += 32;
    }
    // scalar remainder
    for i in offset..file.len() {
        if file[i] == character {
            indices.push(i);
        }
    }
    indices
}

// Scalar fallback for non-AVX2 targets / NEON path placeholder
fn find_char_scalar(character: u8, file: &[u8]) -> Vec<usize> {
    file.iter()
        .enumerate()
        .filter(|&(_, &b)| b == character)
        .map(|(i, _)| i)
        .collect()
}

fn find_lt_brackets(src: &[u8]) -> Vec<usize> {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("avx2") {
        return unsafe { find_char_avx2(b'<', src) };
    }
    find_char_scalar(b'<', src)
}

// ---- Token -------------------------------------------------

#[derive(Debug, Clone)]
pub enum TokenKind {
    OpenTag {
        tag: Tag,
        attrs: Vec<(Vec<u8>, Vec<u8>)>,
    },
    CloseTag {
        tag: Tag,
    },
    Text {
        content: Vec<u8>,
    },
    SelfClose {
        tag: Tag,
        attrs: Vec<(Vec<u8>, Vec<u8>)>,
    },
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

// ---- Span tracker (line/col from byte offset) --------------

struct SourceMap {
    line_starts: Vec<u32>, // byte offset of each line start
}

impl SourceMap {
    fn build(src: &[u8]) -> Self {
        let mut starts = vec![0u32];
        for (i, &b) in src.iter().enumerate() {
            if b == b'\n' {
                starts.push(i as u32 + 1);
            }
        }
        Self {
            line_starts: starts,
        }
    }

    fn locate(&self, offset: usize) -> (u32, u32) {
        let offset = offset as u32;
        let line = self
            .line_starts
            .partition_point(|&s| s <= offset)
            .saturating_sub(1);
        let col = offset - self.line_starts[line];
        (line as u32 + 1, col + 1)
    }
}

// ---- Tokenizer ---------------------------------------------

pub fn tokenize(src: &[u8]) -> Vec<Token> {
    let map = SourceMap::build(src);
    let lt_pos = find_lt_brackets(src);
    let mut tokens = Vec::with_capacity(lt_pos.len() * 2);
    let mut cursor = 0usize;

    for &lt in &lt_pos { // all the <
        // A raw-text element may have consumed angle brackets which the
        // SIMD pre-scan found inside its contents.
        if lt < cursor { //<...
            continue;
        }

        // text node before this tag
        if lt > cursor { //before the <
            let text = &src[cursor..lt];
            if !text.is_empty() {
                let (line, col) = map.locate(cursor);
                tokens.push(Token {
                    kind: TokenKind::Text {
                        content: text.to_vec(),
                    },
                    span: Span {
                        byte_start: cursor as u32,
                        byte_end: lt as u32,
                        line,
                        col,
                    },
                });
            }
        }

        // find matching >
        let Some(rel_gt) = src[lt..].iter().position(|&b| b == b'>') else {
            cursor = lt + 1;
            continue;
        };
        let gt = lt + rel_gt;
        let inner = &src[lt + 1..gt]; // bytes between < and >

        let (line, col) = map.locate(lt);
        let span = Span {
            byte_start: lt as u32,
            byte_end: gt as u32 + 1,
            line,
            col,
        };

        // skip comments and doctype
        if inner.starts_with(b"!") || inner.starts_with(b"?") {
            cursor = gt + 1;
            continue;
        }

        let token = if inner.starts_with(b"/") {
            // close tag
            let name = trim_ws(
                inner[1..]
                    .split(|b| b" \t\n\r/".contains(b))
                    .next()
                    .unwrap_or(&[]),
            );
            let tag = Tag::from_bytes(&ascii_lower(name));
            Token {
                kind: TokenKind::CloseTag { tag },
                span,
            }
        } else {
            // open or self-closing tag
            let (name_bytes, rest) = split_tag_name(inner);
            let tag = Tag::from_bytes(&ascii_lower(name_bytes));
            let attrs = parse_attrs(rest);
            // let self_closing = inner.ends_with(b"/") || tag.is_void(); //sus it was reading the href and interpreting what was inside the liink as a self closing tag
            let self_closing = |mysterious_tag: &[u8]| -> bool {
                let trimmed = mysterious_tag;
                let Some(before_slash) = trimmed.strip_suffix(b"/") else {
                    return tag.is_void();
                };
                before_slash == name_bytes
                    || before_slash.last().is_some_and(u8::is_ascii_whitespace)
                    || tag.is_void()
            };
            let is_self_closing = self_closing(inner);
            if is_self_closing {
                Token {
                    kind: TokenKind::SelfClose { tag, attrs },
                    span,
                }
            } else {
                Token {
                    kind: TokenKind::OpenTag { tag, attrs },
                    span,
                }
            }
        };

        let is_style_open = matches!(
            &token.kind,
            TokenKind::OpenTag {
                tag: Tag::Style,
                ..
            }
        );
        tokens.push(token);
        cursor = gt + 1;

        // HTML treats <style> as a raw-text element: only </style> ends it.
        // Preserve these bytes exactly; CSS whitespace and '<' characters
        // must not be interpreted or normalized by the HTML tokenizer.
        if is_style_open {
            if let Some(close_start) = find_style_end_tag(src, cursor) {
                if let Some(rel_close_gt) = src[close_start..].iter().position(|&b| b == b'>') {
                    let close_end = close_start + rel_close_gt + 1;
                    if close_start > cursor {
                        let (line, col) = map.locate(cursor);
                        tokens.push(Token {
                            kind: TokenKind::Text {
                                content: src[cursor..close_start].to_vec(),
                            },
                            span: Span {
                                byte_start: cursor as u32,
                                byte_end: close_start as u32,
                                line,
                                col,
                            },
                        });
                    }
                    let (line, col) = map.locate(close_start);
                    tokens.push(Token {
                        kind: TokenKind::CloseTag { tag: Tag::Style },
                        span: Span {
                            byte_start: close_start as u32,
                            byte_end: close_end as u32,
                            line,
                            col,
                        },
                    });
                    cursor = close_end;
                }
            } else if cursor < src.len() {
                let (line, col) = map.locate(cursor);
                tokens.push(Token {
                    kind: TokenKind::Text {
                        content: src[cursor..].to_vec(),
                    },
                    span: Span {
                        byte_start: cursor as u32,
                        byte_end: src.len() as u32,
                        line,
                        col,
                    },
                });
                cursor = src.len();
            }
        }
    }

    // trailing text
    if cursor < src.len() {
        let text = &src[cursor..];
        if !text.is_empty() {
            let (line, col) = map.locate(cursor);
            tokens.push(Token {
                kind: TokenKind::Text {
                    content: text.to_vec(),
                },
                span: Span {
                    byte_start: cursor as u32,
                    byte_end: src.len() as u32,
                    line,
                    col,
                },
            });
        }
    }
    // println!("TOKENS: {:?}", tokens);
    tokens
}

// struct Replacer<'a> { // do later, less heap and more cache locality
//     ac: AhoCorasick,
//     values: Vec
// }
// ---- Parser (tokens → flat DOM) ----------------------------

pub fn parse(src: &[u8]) -> (Dom, Vec<Diagnostic>) {
    println!("parse");
    let tokens = tokenize(src); //sus?
    let mut dom = Dom::new();
    let mut diags: Vec<Diagnostic> = Vec::new();

    // stack of (node_id, tag, span) — tracks open elements
    let mut stack: Vec<(u32, Tag, Span)> = vec![(0, Tag::Root, Span::default())];

    for token in &tokens {
        println!("{:?} at {}:{}", token.kind, token.span.line, token.span.col);
        let parent = stack.last().map(|s| s.0).unwrap_or(0);

        match &token.kind {
            TokenKind::OpenTag { tag, attrs } => {
                let node = dom.push_node(tag.clone(), parent, token.span);
                dom.push_attrs(node, attrs);
                stack.push((node, tag.clone(), token.span));
            }

            TokenKind::SelfClose { tag, attrs } => {
                let node = dom.push_node(tag.clone(), parent, token.span);
                dom.push_attrs(node, attrs);
                // no stack push — void elements have no children
            }

            TokenKind::CloseTag { tag } => {
                // find matching open tag in stack
                let pos = stack.iter().rposition(|(_, t, _)| t == tag);
                if let Some(pos) = pos {
                    // pop everything above it (implicit closes) and emit diagnostics
                    while stack.len() > pos + 1 {
                        let (_, unclosed_tag, unclosed_span) = stack.pop().unwrap();
                        if unclosed_tag != Tag::Root {
                            diags.push(Diagnostic::unclosed(unclosed_tag, unclosed_span));
                        }
                    }
                    stack.pop(); // pop the matched tag
                } else {
                    diags.push(Diagnostic::unexpected_close(tag.clone(), token.span));
                }
            }

            TokenKind::Text { content } => {
                // text always attaches to current parent — rich text, no exceptions
                let parent_tag = stack.last().map(|s| s.1.clone());
                let swallow = parent_tag
                    .as_ref()
                    .map(|t| t.swallow_contents())
                    .unwrap_or(false);
                let map = HashMap::from([("&rsquo;", "’"), ("&amp;", "&"), ("&lt;", "<"), ("&raquo;", "»"),
("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&nbsp;", "\u{00A0}"), ("&lsquo;", "‘"),
("&ldquo;", "“"), ("&rdquo;", "”"), ("&ndash;", "–"), ("&mdash;", "—"), ("&hellip;", "…"), 
("&bull;", "•"), ("&middot;", "·"), ("&copy;", "©"), ("&reg;", "®"), ("&trade;", "™"), ("&euro;", "€"), ("&pound;", "£")
                ]);
                let ac = AhoCorasick::new(map.keys()).unwrap();

                if !swallow && !content.is_empty() {
                    let values: Vec<&str> = map.values().copied().collect();
                    let decoded = ac.replace_all(&String::from_utf8_lossy(content), &values);

                    let decoded = String::from_utf8_lossy(content).replace("&rsquo;", "’"); //need to add the rest, likely will need a lot
                    dom.push_text_node(parent, decoded.as_bytes(), token.span);
                }
            }
        }
    }

    // anything still open at EOF is an error
    for (_, tag, span) in stack.into_iter().skip(1) {
        diags.push(Diagnostic::unclosed(tag, span));
    }

    (dom, diags)
}

// ---- Attribute parser --------------------------------------

fn parse_attrs(src: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut attrs = Vec::new();
    let mut i = 0;
    let src = trim_ws(src);

    while i < src.len() {
        // skip whitespace
        while i < src.len() && src[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= src.len() {
            break;
        }

        // read key
        let key_start = i;
        while i < src.len() && src[i] != b'=' && !src[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = src[key_start..i].to_vec();
        if key.is_empty() {
            i += 1;
            continue;
        }

        // skip whitespace + =
        while i < src.len() && src[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= src.len() || src[i] != b'=' {
            attrs.push((key, b"true".to_vec()));
            continue;
        }
        i += 1; // skip =
        while i < src.len() && src[i].is_ascii_whitespace() {
            i += 1;
        }

        // read value
        let val = if i < src.len() && (src[i] == b'"' || src[i] == b'\'') {
            let q = src[i];
            i += 1;
            let start = i;
            while i < src.len() && src[i] != q {
                i += 1;
            }
            let v = src[start..i].to_vec();
            if i < src.len() {
                i += 1;
            } // skip closing quote
            v
        } else {
            let start = i;
            while i < src.len() && !src[i].is_ascii_whitespace() {
                i += 1;
            }
            src[start..i].to_vec()
        };

        attrs.push((key, val));
    }
    attrs
}

// ---- Helpers -----------------------------------------------

fn split_tag_name(src: &[u8]) -> (&[u8], &[u8]) {
    // returns the tag name, and wtv it was after it separately
    let end = src
        .iter()
        .position(|b| b" \t\n\r/".contains(b))
        .unwrap_or(src.len());
    (&src[..end], if end < src.len() { &src[end..] } else { b"" })
}

fn trim_ws(s: &[u8]) -> &[u8] {
    let s = s
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|i| &s[i..])
        .unwrap_or(b"");
    s.iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map(|i| &s[..=i])
        .unwrap_or(b"")
}

fn ascii_lower(s: &[u8]) -> Vec<u8> {
    s.iter().map(|b| b.to_ascii_lowercase()).collect()
}

fn find_style_end_tag(src: &[u8], start: usize) -> Option<usize> {
    const PREFIX: &[u8] = b"</style";
    if start >= src.len() {
        return None;
    }

    src[start..]
        .windows(PREFIX.len())
        .enumerate()
        .find(|(offset, window)| {
            if !window.eq_ignore_ascii_case(PREFIX) {
                return false;
            }
            let boundary = start + offset + PREFIX.len();
            src.get(boundary)
                .is_some_and(|byte| *byte == b'>' || byte.is_ascii_whitespace())
        })
        .map(|(offset, _)| start + offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_is_tokenized_as_exact_raw_text() {
        let css = b"\n  p::before { content: '<tag></stylesheet>'; }\n";
        let mut source = b"<style>".to_vec();
        source.extend_from_slice(css);
        source.extend_from_slice(b"</STYLE><p>visible</p>");

        let tokens = tokenize(&source);
        assert!(matches!(
            tokens[0].kind,
            TokenKind::OpenTag {
                tag: Tag::Style,
                ..
            }
        ));
        match &tokens[1].kind {
            TokenKind::Text { content } => assert_eq!(content, css),
            other => panic!("expected raw style text, got {other:?}"),
        }
        assert!(matches!(
            tokens[2].kind,
            TokenKind::CloseTag { tag: Tag::Style }
        ));
        assert!(matches!(
            tokens[3].kind,
            TokenKind::OpenTag { tag: Tag::P, .. }
        ));
    }

    #[test]
    fn style_text_survives_in_the_dom() {
        let css = b"\n  p { color: red; }\n";
        let mut source = b"<style>".to_vec();
        source.extend_from_slice(css);
        source.extend_from_slice(b"</style>");

        let (dom, diagnostics) = parse(&source);
        assert!(diagnostics.is_empty());
        let style = dom.children_of(0).next().expect("style element");
        let text = dom.children_of(style).next().expect("style text node");
        assert_eq!(dom.tags[style as usize], Tag::Style);
        assert_eq!(dom.text_bytes(dom.text_data_of(text).unwrap()), css);
    }

    #[test]
    fn unclosed_style_consumes_raw_text_to_eof() {
        let (dom, diagnostics) = parse(b"<style>p { content: '<not-a-tag>'; }");
        assert_eq!(diagnostics.len(), 1);
        let style = dom.children_of(0).next().expect("style element");
        let text = dom.children_of(style).next().expect("style text node");
        assert_eq!(
            dom.text_bytes(dom.text_data_of(text).unwrap()),
            b"p { content: '<not-a-tag>'; }"
        );
    }
}
