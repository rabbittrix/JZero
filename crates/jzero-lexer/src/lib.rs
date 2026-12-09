//! Lexical analysis for the JZero compiler Phase 1 Java subset.

use jzero_ast::Span;
use std::fmt;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub lexeme: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Public,
    Class,
    Static,
    Void,
    String,
    Int, // for String[] tokenization path we use String + LBracket + RBracket
    Ident,
    StringLiteral,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semicolon,
    Dot,
    Eof,
}

#[derive(Debug, Error)]
pub enum LexError {
    #[error("unexpected character {chr:?} at byte {pos}")]
    UnexpectedChar { chr: char, pos: usize },
    #[error("unterminated string literal starting at byte {start}")]
    UnterminatedString { start: usize },
}

pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    let mut tokens = Vec::new();
    let mut i = 0;
    let bytes = source.as_bytes();

    while i < bytes.len() {
        let start = i;
        let b = bytes[i];

        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        match b {
            b'(' => {
                push_single(&mut tokens, source, TokenKind::LParen, start, &mut i);
            }
            b')' => {
                push_single(&mut tokens, source, TokenKind::RParen, start, &mut i);
            }
            b'{' => {
                push_single(&mut tokens, source, TokenKind::LBrace, start, &mut i);
            }
            b'}' => {
                push_single(&mut tokens, source, TokenKind::RBrace, start, &mut i);
            }
            b'[' => {
                push_single(&mut tokens, source, TokenKind::LBracket, start, &mut i);
            }
            b']' => {
                push_single(&mut tokens, source, TokenKind::RBracket, start, &mut i);
            }
            b';' => {
                push_single(&mut tokens, source, TokenKind::Semicolon, start, &mut i);
            }
            b'.' => {
                push_single(&mut tokens, source, TokenKind::Dot, start, &mut i);
            }
            b'"' => {
                i += 1;
                let lit_start = i;
                let mut value = String::new();
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        let esc = bytes[i + 1];
                        i += 2;
                        value.push(match esc {
                            b'n' => '\n',
                            b't' => '\t',
                            b'r' => '\r',
                            b'\\' => '\\',
                            b'"' => '"',
                            _ => return Err(LexError::UnexpectedChar {
                                chr: esc as char,
                                pos: i - 1,
                            }),
                        });
                    } else {
                        value.push(bytes[i] as char);
                        i += 1;
                    }
                }
                if i >= bytes.len() {
                    return Err(LexError::UnterminatedString { start });
                }
                i += 1; // closing quote
                tokens.push(Token {
                    kind: TokenKind::StringLiteral,
                    span: Span::new(start, i),
                    lexeme: value,
                });
                let _ = lit_start;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                while i < bytes.len() {
                    let c = bytes[i];
                    if c.is_ascii_alphanumeric() || c == b'_' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                let lexeme = source[start..i].to_string();
                let kind = match lexeme.as_str() {
                    "public" => TokenKind::Public,
                    "class" => TokenKind::Class,
                    "static" => TokenKind::Static,
                    "void" => TokenKind::Void,
                    "String" => TokenKind::String,
                    "int" => TokenKind::Int,
                    _ => TokenKind::Ident,
                };
                tokens.push(Token {
                    kind,
                    span: Span::new(start, i),
                    lexeme,
                });
            }
            _ => {
                return Err(LexError::UnexpectedChar {
                    chr: b as char,
                    pos: start,
                });
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(source.len(), source.len()),
        lexeme: String::new(),
    });
    Ok(tokens)
}

fn push_single(
    tokens: &mut Vec<Token>,
    source: &str,
    kind: TokenKind,
    start: usize,
    i: &mut usize,
) {
    *i += 1;
    tokens.push(Token {
        kind,
        span: Span::new(start, *i),
        lexeme: source[start..*i].to_string(),
    });
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lex_hello_world_snippet() {
        let src = r#"System.out.println("Hi");"#;
        let tokens = lex(src).unwrap();
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Ident && t.lexeme == "System"));
        assert!(tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLiteral) && t.lexeme == "Hi"));
    }
}