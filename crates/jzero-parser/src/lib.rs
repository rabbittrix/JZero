//! Recursive-descent parser for the JZero compiler Phase 1 Java subset.
//!
//! A future revision may move token combinators to chumsky; the lexer is already
//! structured for combinator composition.

use jzero_ast::*;
use jzero_lexer::{lex, Token, TokenKind};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error(transparent)]
    Lex(#[from] jzero_lexer::LexError),
    #[error("{message} at byte {pos}")]
    Syntax { message: String, pos: usize },
}

pub fn parse_source(source: &str) -> Result<CompilationUnit, ParseError> {
    let tokens = lex(source)?;
    Parser::new(&tokens).parse_compilation_unit()
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn bump(&mut self) -> &Token {
        let t = &self.tokens[self.pos];
        if t.kind != TokenKind::Eof {
            self.pos += 1;
        }
        t
    }

    fn expect(&mut self, kind: TokenKind, msg: &str) -> Result<Token, ParseError> {
        let t = self.bump().clone();
        if t.kind != kind {
            return Err(ParseError::Syntax {
                message: format!("expected {msg}, found {:?}", t.kind),
                pos: t.span.start,
            });
        }
        Ok(t)
    }

    fn parse_compilation_unit(mut self) -> Result<CompilationUnit, ParseError> {
        let start = self.peek().span.start;
        self.expect(TokenKind::Public, "public")?;
        self.expect(TokenKind::Class, "class")?;
        let name_tok = self.expect(TokenKind::Ident, "class name")?;
        let name = name_tok.lexeme.clone();
        self.expect(TokenKind::LBrace, "{")?;
        let mut methods = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            methods.push(self.parse_method()?);
        }
        let end_tok = self.expect(TokenKind::RBrace, "}")?;
        Ok(CompilationUnit {
            span: Span::new(start, end_tok.span.end),
            class: ClassDecl {
                span: Span::new(name_tok.span.start, end_tok.span.end),
                name,
                methods,
            },
        })
    }

    fn parse_method(&mut self) -> Result<MethodDecl, ParseError> {
        let start = self.peek().span.start;
        self.expect(TokenKind::Public, "public")?;
        let is_static = if self.peek().kind == TokenKind::Static {
            self.bump();
            true
        } else {
            false
        };
        self.expect(TokenKind::Void, "void")?;
        let name_tok = self.expect(TokenKind::Ident, "method name")?;
        self.expect(TokenKind::LParen, "(")?;
        let mut parameters = Vec::new();
        if self.peek().kind != TokenKind::RParen {
            parameters.push(self.parse_parameter()?);
        }
        self.expect(TokenKind::RParen, ")")?;
        let body = self.parse_block()?;
        Ok(MethodDecl {
            span: Span::new(start, body.span.end),
            name: name_tok.lexeme,
            is_static,
            return_type: TypeName::Void(Span::new(start, start)),
            parameters,
            body,
        })
    }

    fn parse_parameter(&mut self) -> Result<Parameter, ParseError> {
        let start = self.peek().span.start;
        self.expect(TokenKind::String, "String")?;
        self.expect(TokenKind::LBracket, "[")?;
        self.expect(TokenKind::RBracket, "]")?;
        let name_tok = self.expect(TokenKind::Ident, "parameter name")?;
        Ok(Parameter {
            span: Span::new(start, name_tok.span.end),
            ty: TypeName::StringArray(Span::new(start, name_tok.span.start)),
            name: name_tok.lexeme,
        })
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        let start = self.expect(TokenKind::LBrace, "{")?.span.start;
        let mut statements = Vec::new();
        while self.peek().kind != TokenKind::RBrace {
            statements.push(self.parse_statement()?);
        }
        let end = self.expect(TokenKind::RBrace, "}")?.span.end;
        Ok(Block {
            span: Span::new(start, end),
            statements,
        })
    }

    fn parse_statement(&mut self) -> Result<Stmt, ParseError> {
        let expr = self.parse_expr()?;
        let semi = self.expect(TokenKind::Semicolon, ";")?;
        Ok(Stmt::Expr(ExprStmt {
            span: Span::new(expr.span().start, semi.span.end),
            expr,
        }))
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek().kind {
                TokenKind::Dot => {
                    self.bump();
                    let name_tok = self.expect(TokenKind::Ident, "field or method")?;
                    let span = expr.span().merge(name_tok.span);
                    if self.peek().kind == TokenKind::LParen {
                        self.bump();
                        let mut args = Vec::new();
                        if self.peek().kind != TokenKind::RParen {
                            args.push(self.parse_expr()?);
                            while self.peek().kind == TokenKind::Dot {
                                // only single-arg println for phase 1
                                break;
                            }
                        }
                        self.expect(TokenKind::RParen, ")")?;
                        expr = Expr::MethodCall(MethodCall {
                            span,
                            receiver: Some(Box::new(expr)),
                            name: name_tok.lexeme,
                            args,
                        });
                    } else {
                        expr = Expr::FieldAccess(FieldAccess {
                            span,
                            receiver: Box::new(expr),
                            name: name_tok.lexeme,
                        });
                    }
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let t = self.bump();
        match t.kind {
            TokenKind::StringLiteral => Ok(Expr::StringLit(StringLit {
                span: t.span,
                value: t.lexeme.clone(),
            })),
            TokenKind::Ident => Ok(Expr::Name(NameRef {
                span: t.span,
                name: t.lexeme.clone(),
            })),
            _ => Err(ParseError::Syntax {
                message: format!("unexpected token {:?}", t.kind),
                pos: t.span.start,
            }),
        }
    }
}

trait SpanExt {
    fn span(&self) -> Span;
}

impl SpanExt for Expr {
    fn span(&self) -> Span {
        match self {
            Expr::Name(n) => n.span,
            Expr::StringLit(s) => s.span,
            Expr::FieldAccess(f) => f.span,
            Expr::MethodCall(m) => m.span,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;

    #[test]
    fn parse_hello_world() {
        let unit = parse_source(HELLO).unwrap();
        assert_eq!(unit.class.name, "HelloWorld");
        let main = unit.main_method().expect("main");
        assert_eq!(main.body.statements.len(), 1);
    }
}