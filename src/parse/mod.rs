pub mod dom;
pub mod tokenizer;

pub use tokenizer::{parse, tokenize, Diagnostic, ParseError, Token, TokenKind};
