//! JZero Lexer - High-performance tokenizer for Java subset
//!
//! Converts source code into a stream of tokens.

use jzero_ast::Span;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LexerError {
    #[error("Unexpected character '{char}' at position {position}")]
    UnexpectedChar { char: char, position: usize },

    #[error("Unterminated string literal starting at position {position}")]
    UnterminatedString { position: usize },

    #[error("Invalid number literal at position {position}")]
    InvalidNumber { position: usize },
}

/// Token types
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Class,
    Public,
    Private,
    Protected,
    Static,
    Void,
    Return,
    If,
    Else,
    While,
    For,
    Break,
    Continue,
    Let,
    New,
    Extends,
    Super,
    True,
    False,
    Null,

    // Types
    Int,
    Long,
    Float,
    Double,
    Boolean,
    Char,
    Byte,
    Short,
    String,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    BangEq,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    BitAnd,
    BitOr,
    Shl,
    Or,
    Not,
    Assign,

    // Delimiters
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semicolon,
    Comma,
    Dot,
    Colon,
    At,
    Question,

    // Literals
    IntLiteral(i64),
    FloatLiteral(f64),
    StringLiteral(String),
    CharLiteral(char),
    BoolLiteral(bool),

    // Identifiers
    Ident(String),

    // Special
    Eof,
}

/// Token with span
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Lexer
pub struct Lexer<'a> {
    #[allow(dead_code)]
    source: &'a str,
    chars: Vec<char>,
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            chars: source.chars().collect(),
            pos: 0,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexerError> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace();

            if self.pos >= self.chars.len() {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span: Span::new(self.pos, self.pos),
                });
                break;
            }

            let token = self.next_token()?;
            let is_eof = token.kind == TokenKind::Eof;
            tokens.push(token);
            if is_eof {
                break;
            }
        }

        Ok(tokens)
    }

    fn skip_whitespace(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
        // Line comments (bootstrap subset)
        if self.pos + 1 < self.chars.len()
            && self.chars[self.pos] == '/'
            && self.chars[self.pos + 1] == '/'
        {
            self.pos += 2;
            while self.pos < self.chars.len() && self.chars[self.pos] != '\n' {
                self.pos += 1;
            }
            self.skip_whitespace();
        }
    }

    fn next_token(&mut self) -> Result<Token, LexerError> {
        let start = self.pos;
        let ch = self.chars[self.pos];

        match ch {
            '+' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Plus,
                    span: Span::new(start, self.pos),
                })
            }
            '-' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Minus,
                    span: Span::new(start, self.pos),
                })
            }
            '*' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Star,
                    span: Span::new(start, self.pos),
                })
            }
            '/' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Slash,
                    span: Span::new(start, self.pos),
                })
            }
            '%' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Percent,
                    span: Span::new(start, self.pos),
                })
            }
            '=' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '=' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::EqEq,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::Assign,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '!' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '=' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::BangEq,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::Not,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '<' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '<' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::Shl,
                        span: Span::new(start, self.pos),
                    })
                } else if self.pos < self.chars.len() && self.chars[self.pos] == '=' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::Le,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::Lt,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '>' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '=' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::Ge,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::Gt,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '&' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '&' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::And,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::BitAnd,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '|' => {
                self.pos += 1;
                if self.pos < self.chars.len() && self.chars[self.pos] == '|' {
                    self.pos += 1;
                    Ok(Token {
                        kind: TokenKind::Or,
                        span: Span::new(start, self.pos),
                    })
                } else {
                    Ok(Token {
                        kind: TokenKind::BitOr,
                        span: Span::new(start, self.pos),
                    })
                }
            }
            '?' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Question,
                    span: Span::new(start, self.pos),
                })
            }
            '(' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::LParen,
                    span: Span::new(start, self.pos),
                })
            }
            ')' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::RParen,
                    span: Span::new(start, self.pos),
                })
            }
            '{' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::LBrace,
                    span: Span::new(start, self.pos),
                })
            }
            '}' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::RBrace,
                    span: Span::new(start, self.pos),
                })
            }
            '[' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::LBracket,
                    span: Span::new(start, self.pos),
                })
            }
            ']' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::RBracket,
                    span: Span::new(start, self.pos),
                })
            }
            ';' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Semicolon,
                    span: Span::new(start, self.pos),
                })
            }
            ',' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Comma,
                    span: Span::new(start, self.pos),
                })
            }
            '.' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Dot,
                    span: Span::new(start, self.pos),
                })
            }
            ':' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::Colon,
                    span: Span::new(start, self.pos),
                })
            }
            '@' => {
                self.pos += 1;
                Ok(Token {
                    kind: TokenKind::At,
                    span: Span::new(start, self.pos),
                })
            }
            '"' => self.lex_string(start),
            '\'' => self.lex_char(start),
            c if c.is_ascii_digit() => self.lex_number(start),
            c if c.is_ascii_alphabetic() || c == '_' => self.lex_ident_or_keyword(start),
            _ => Err(LexerError::UnexpectedChar {
                char: ch,
                position: start,
            }),
        }
    }

    fn lex_string(&mut self, start: usize) -> Result<Token, LexerError> {
        self.pos += 1; // skip opening quote
        let mut value = String::new();

        while self.pos < self.chars.len() && self.chars[self.pos] != '"' {
            if self.chars[self.pos] == '\\' {
                self.pos += 1;
                if self.pos >= self.chars.len() {
                    return Err(LexerError::UnterminatedString { position: start });
                }
                match self.chars[self.pos] {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    '\\' => value.push('\\'),
                    '"' => value.push('"'),
                    _ => value.push(self.chars[self.pos]),
                }
            } else {
                value.push(self.chars[self.pos]);
            }
            self.pos += 1;
        }

        if self.pos >= self.chars.len() {
            return Err(LexerError::UnterminatedString { position: start });
        }

        self.pos += 1; // skip closing quote

        Ok(Token {
            kind: TokenKind::StringLiteral(value),
            span: Span::new(start, self.pos),
        })
    }

    fn lex_char(&mut self, start: usize) -> Result<Token, LexerError> {
        self.pos += 1; // skip opening quote

        if self.pos >= self.chars.len() {
            return Err(LexerError::UnexpectedChar {
                char: '\'',
                position: start,
            });
        }

        let ch = if self.chars[self.pos] == '\\' {
            self.pos += 1;
            if self.pos >= self.chars.len() {
                return Err(LexerError::UnexpectedChar {
                    char: '\'',
                    position: start,
                });
            }
            match self.chars[self.pos] {
                'n' => '\n',
                't' => '\t',
                '\\' => '\\',
                '\'' => '\'',
                _ => self.chars[self.pos],
            }
        } else {
            self.chars[self.pos]
        };

        self.pos += 1;

        if self.pos >= self.chars.len() || self.chars[self.pos] != '\'' {
            return Err(LexerError::UnexpectedChar {
                char: '\'',
                position: self.pos,
            });
        }

        self.pos += 1; // skip closing quote

        Ok(Token {
            kind: TokenKind::CharLiteral(ch),
            span: Span::new(start, self.pos),
        })
    }

    fn lex_number(&mut self, start: usize) -> Result<Token, LexerError> {
        if self.chars[self.pos] == '0'
            && self.pos + 1 < self.chars.len()
            && (self.chars[self.pos + 1] == 'x' || self.chars[self.pos + 1] == 'X')
        {
            self.pos += 2;
            let hex_start = self.pos;
            while self.pos < self.chars.len()
                && self.chars[self.pos].is_ascii_hexdigit()
            {
                self.pos += 1;
            }
            if hex_start == self.pos {
                return Err(LexerError::InvalidNumber { position: start });
            }
            let hex_str: String = self.chars[hex_start..self.pos].iter().collect();
            let val = i64::from_str_radix(&hex_str, 16)
                .map_err(|_| LexerError::InvalidNumber { position: start })?;
            return Ok(Token {
                kind: TokenKind::IntLiteral(val),
                span: Span::new(start, self.pos),
            });
        }

        let mut num_str = String::new();
        let mut is_float = false;

        while self.pos < self.chars.len()
            && (self.chars[self.pos].is_ascii_digit() || self.chars[self.pos] == '.')
        {
            if self.chars[self.pos] == '.' {
                if is_float {
                    break;
                }
                is_float = true;
            }
            num_str.push(self.chars[self.pos]);
            self.pos += 1;
        }

        if is_float {
            match num_str.parse::<f64>() {
                Ok(val) => Ok(Token {
                    kind: TokenKind::FloatLiteral(val),
                    span: Span::new(start, self.pos),
                }),
                Err(_) => Err(LexerError::InvalidNumber { position: start }),
            }
        } else {
            match num_str.parse::<i64>() {
                Ok(val) => Ok(Token {
                    kind: TokenKind::IntLiteral(val),
                    span: Span::new(start, self.pos),
                }),
                Err(_) => Err(LexerError::InvalidNumber { position: start }),
            }
        }
    }

    fn lex_ident_or_keyword(&mut self, start: usize) -> Result<Token, LexerError> {
        let mut ident = String::new();

        while self.pos < self.chars.len()
            && (self.chars[self.pos].is_ascii_alphanumeric() || self.chars[self.pos] == '_')
        {
            ident.push(self.chars[self.pos]);
            self.pos += 1;
        }

        let kind = match ident.as_str() {
            "class" => TokenKind::Class,
            "public" => TokenKind::Public,
            "private" => TokenKind::Private,
            "protected" => TokenKind::Protected,
            "static" => TokenKind::Static,
            "void" => TokenKind::Void,
            "return" => TokenKind::Return,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "let" => TokenKind::Let,
            "new" => TokenKind::New,
            "extends" => TokenKind::Extends,
            "super" => TokenKind::Super,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            "int" => TokenKind::Int,
            "long" => TokenKind::Long,
            "float" => TokenKind::Float,
            "double" => TokenKind::Double,
            "boolean" => TokenKind::Boolean,
            "char" => TokenKind::Char,
            "byte" => TokenKind::Byte,
            "short" => TokenKind::Short,
            "String" => TokenKind::String,
            _ => TokenKind::Ident(ident),
        };

        Ok(Token {
            kind,
            span: Span::new(start, self.pos),
        })
    }
}

/// Tokenize a full source file (convenience for the parser and CLI).
pub fn lex(source: &str) -> Result<Vec<Token>, LexerError> {
    Lexer::new(source).tokenize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello_world() {
        let source = r#"
            public class HelloWorld {
                public static void main(String[] args) {
                    System.out.println("Hello, JZero!");
                }
            }
        "#;

        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();

        assert!(!tokens.is_empty());
        assert_eq!(tokens[0].kind, TokenKind::Public);
        assert_eq!(tokens[1].kind, TokenKind::Class);
    }

    #[test]
    fn test_numbers() {
        let source = "42 3.14";
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].kind, TokenKind::IntLiteral(42));
        assert_eq!(tokens[1].kind, TokenKind::FloatLiteral(3.14));
    }

    #[test]
    fn test_string() {
        let source = r#""Hello, World!""#;
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].kind,
            TokenKind::StringLiteral("Hello, World!".to_string())
        );
    }

    #[test]
    fn lex_hello_world_snippet() {
        let src = r#"System.out.println("Hi");"#;
        let tokens = lex(src).unwrap();
        assert!(tokens.iter().any(|t| matches!(
            &t.kind,
            TokenKind::Ident(name) if name == "System"
        )));
        assert!(tokens.iter().any(|t| matches!(
            &t.kind,
            TokenKind::StringLiteral(value) if value == "Hi"
        )));
    }
}
