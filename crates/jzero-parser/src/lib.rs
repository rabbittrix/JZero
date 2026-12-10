//! JZero Parser - Recursive descent parser for Java subset
//!
//! Converts token stream into AST.

use std::error::Error;
use std::fmt;

use jzero_ast::*;
use jzero_lexer::{LexerError, Token, TokenKind, lex};

#[derive(Debug, Clone)]
pub enum ParseError {
    UnexpectedToken {
        token: TokenKind,
        span: Span,
    },
    Expected {
        expected: String,
        found: TokenKind,
        span: Span,
    },
    Lexer(LexerError),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::UnexpectedToken { token, span } => {
                write!(f, "Unexpected token {token:?} at {span}")
            }
            ParseError::Expected {
                expected,
                found,
                span,
            } => write!(f, "Expected {expected} but found {found:?} at {span}"),
            ParseError::Lexer(e) => write!(f, "Lexer error: {e}"),
        }
    }
}

impl Error for ParseError {}

impl From<LexerError> for ParseError {
    fn from(err: LexerError) -> Self {
        ParseError::Lexer(err)
    }
}

pub fn parse_source(source: &str) -> Result<Program, ParseError> {
    let tokens = lex(source)?;
    Parser::new(tokens).parse_program()
}

/// Parser
pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut classes = Vec::new();
        let mut functions = Vec::new();

        while !self.is_at_end() {
            if self.starts_class() {
                classes.push(self.parse_class()?);
            } else {
                functions.push(self.parse_function()?);
            }
        }

        Ok(Program { classes, functions })
    }

    fn starts_class(&self) -> bool {
        let i = self.skip_annotation_prefix(self.pos);
        if i < self.tokens.len() && self.tokens[i].kind == TokenKind::Class {
            return true;
        }
        let mut j = i;
        while j < self.tokens.len() {
            match self.tokens[j].kind {
                TokenKind::Public | TokenKind::Private | TokenKind::Protected => j += 1,
                TokenKind::Class => return true,
                _ => return false,
            }
        }
        false
    }

    /// Skips `@Anno` / `@Anno(...)` tokens at `start` without advancing `self.pos`.
    fn skip_annotation_prefix(&self, start: usize) -> usize {
        let mut i = start;
        while i < self.tokens.len() && self.tokens[i].kind == TokenKind::At {
            i += 1;
            while i < self.tokens.len() {
                match self.tokens[i].kind {
                    TokenKind::Ident(_) => i += 1,
                    TokenKind::LParen => {
                        i += 1;
                        let mut depth = 1usize;
                        while i < self.tokens.len() && depth > 0 {
                            match self.tokens[i].kind {
                                TokenKind::LParen => depth += 1,
                                TokenKind::RParen => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                        }
                        break;
                    }
                    _ => break,
                }
            }
        }
        i
    }

    fn parse_class(&mut self) -> Result<Class, ParseError> {
        let start = self.current_span().start;

        let annotations = self.parse_annotations()?;

        if self.check(&TokenKind::Public) {
            self.advance();
        }

        self.expect(&TokenKind::Class)?;

        let name = match self.advance() {
            TokenKind::Ident(name) => name,
            other => {
                return Err(ParseError::Expected {
                    expected: "class name".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        let type_params = self.parse_type_params()?;

        let parent = if self.check(&TokenKind::Extends) {
            self.advance();
            match self.advance() {
                TokenKind::Ident(name) => Some(name),
                other => {
                    return Err(ParseError::Expected {
                        expected: "parent class name".to_string(),
                        found: other,
                        span: self.previous_span(),
                    });
                }
            }
        } else {
            None
        };

        self.expect(&TokenKind::LBrace)?;

        let mut fields = Vec::new();
        let mut methods = Vec::new();

        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            if self.is_field_declaration() {
                fields.push(self.parse_field()?);
            } else {
                methods.push(self.parse_function()?);
            }
        }

        self.expect(&TokenKind::RBrace)?;

        let end = self.previous_span().end;

        Ok(Class {
            name,
            type_params,
            fields,
            methods,
            parent,
            annotations,
            span: Span::new(start, end),
        })
    }

    fn parse_field(&mut self) -> Result<Field, ParseError> {
        let start = self.current_span().start;

        while self.check(&TokenKind::Public)
            || self.check(&TokenKind::Private)
            || self.check(&TokenKind::Protected)
        {
            self.advance();
        }

        let is_static = if self.check(&TokenKind::Static) {
            self.advance();
            true
        } else {
            false
        };

        let type_ann = self.parse_type()?;

        let name = match self.advance() {
            TokenKind::Ident(name) => name,
            other => {
                return Err(ParseError::Expected {
                    expected: "field name".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        self.expect(&TokenKind::Semicolon)?;

        let end = self.previous_span().end;

        Ok(Field {
            is_static,
            name,
            type_ann,
            span: Span::new(start, end),
        })
    }

    fn parse_function(&mut self) -> Result<Function, ParseError> {
        let start = self.current_span().start;

        let annotations = self.parse_annotations()?;

        while self.check(&TokenKind::Public)
            || self.check(&TokenKind::Private)
            || self.check(&TokenKind::Protected)
        {
            self.advance();
        }

        let is_static = if self.check(&TokenKind::Static) {
            self.advance();
            true
        } else {
            false
        };

        let type_params = self.parse_type_params()?;

        let return_type = self.parse_type()?;

        let name = match self.advance() {
            TokenKind::Ident(name) => name,
            other => {
                return Err(ParseError::Expected {
                    expected: "function name".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        self.expect(&TokenKind::LParen)?;

        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.is_at_end() {
            let param_start = self.current_span().start;
            let param_annotations = self.parse_annotations()?;
            let type_ann = self.parse_type()?;
            let param_name = match self.advance() {
                TokenKind::Ident(name) => name,
                other => {
                    return Err(ParseError::Expected {
                        expected: "parameter name".to_string(),
                        found: other,
                        span: self.previous_span(),
                    });
                }
            };
            let param_end = self.previous_span().end;

            params.push(Param {
                annotations: param_annotations,
                name: param_name,
                type_ann,
                span: Span::new(param_start, param_end),
            });

            if !self.check(&TokenKind::RParen) {
                self.expect(&TokenKind::Comma)?;
            }
        }

        self.expect(&TokenKind::RParen)?;

        let body = self.parse_block()?;

        let end = self.previous_span().end;

        Ok(Function {
            name,
            type_params,
            params,
            return_type,
            body,
            is_static,
            annotations,
            span: Span::new(start, end),
        })
    }

    fn parse_block(&mut self) -> Result<Block, ParseError> {
        let start = self.current_span().start;

        self.expect(&TokenKind::LBrace)?;

        let mut stmts = Vec::new();

        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            stmts.push(self.parse_statement()?);
        }

        self.expect(&TokenKind::RBrace)?;

        let end = self.previous_span().end;

        Ok(Block {
            stmts,
            span: Span::new(start, end),
        })
    }

    fn parse_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.current_span().start;

        let kind = if self.check(&TokenKind::Let) {
            self.advance();
            self.parse_let_statement()?
        } else if self.starts_typed_local_declaration() {
            self.parse_typed_local_statement()?
        } else if self.check(&TokenKind::Return) {
            self.advance();
            self.parse_return_statement()?
        } else if self.check(&TokenKind::If) {
            self.advance();
            self.parse_if_statement()?
        } else if self.check(&TokenKind::While) {
            self.advance();
            self.parse_while_statement()?
        } else if self.check(&TokenKind::For) {
            self.advance();
            self.parse_for_statement()?
        } else if self.check(&TokenKind::Break) {
            self.advance();
            self.expect(&TokenKind::Semicolon)?;
            StmtKind::Break
        } else if self.check(&TokenKind::Continue) {
            self.advance();
            self.expect(&TokenKind::Semicolon)?;
            StmtKind::Continue
        } else if self.check(&TokenKind::LBrace) {
            let block = self.parse_block()?;
            StmtKind::Block(block)
        } else {
            let expr = self.parse_expression()?;

            if self.check(&TokenKind::Assign) {
                self.advance();
                let value = self.parse_expression()?;
                self.expect(&TokenKind::Semicolon)?;
                StmtKind::Assignment {
                    target: expr,
                    value,
                }
            } else {
                self.expect(&TokenKind::Semicolon)?;
                StmtKind::Expr(expr)
            }
        };

        let end = self.previous_span().end;

        Ok(Stmt {
            kind,
            span: Span::new(start, end),
        })
    }

    fn starts_typed_local_declaration(&self) -> bool {
        if !Self::token_starts_type(self.current()) {
            return false;
        }
        let mut p = Parser {
            tokens: self.tokens.clone(),
            pos: self.pos,
        };
        p.parse_type().is_ok() && matches!(p.current(), TokenKind::Ident(_))
    }

    fn token_starts_type(kind: &TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::Int
                | TokenKind::Long
                | TokenKind::Float
                | TokenKind::Double
                | TokenKind::Boolean
                | TokenKind::Char
                | TokenKind::Byte
                | TokenKind::Short
                | TokenKind::String
                | TokenKind::Void
                | TokenKind::Ident(_)
        )
    }

    fn parse_typed_local_statement(&mut self) -> Result<StmtKind, ParseError> {
        let type_ann = self.parse_type()?;
        let name = match self.advance() {
            TokenKind::Ident(name) => name,
            other => {
                return Err(ParseError::Expected {
                    expected: "variable name".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };
        let initializer = if self.check(&TokenKind::Assign) {
            self.advance();
            self.parse_expression()?
        } else {
            return Err(ParseError::Expected {
                expected: "initializer (= ...)".to_string(),
                found: self.current().clone(),
                span: self.current_span(),
            });
        };
        self.expect(&TokenKind::Semicolon)?;
        Ok(StmtKind::Let {
            name,
            type_ann: Some(type_ann),
            initializer,
        })
    }

    fn parse_let_statement(&mut self) -> Result<StmtKind, ParseError> {
        let name = match self.advance() {
            TokenKind::Ident(name) => name,
            other => {
                return Err(ParseError::Expected {
                    expected: "variable name".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        let type_ann = if self.check(&TokenKind::Colon) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(&TokenKind::Assign)?;

        let initializer = self.parse_expression()?;
        self.expect(&TokenKind::Semicolon)?;

        Ok(StmtKind::Let {
            name,
            type_ann,
            initializer,
        })
    }

    fn parse_return_statement(&mut self) -> Result<StmtKind, ParseError> {
        let expr = if self.check(&TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };

        self.expect(&TokenKind::Semicolon)?;

        Ok(StmtKind::Return(expr))
    }

    fn parse_if_statement(&mut self) -> Result<StmtKind, ParseError> {
        self.expect(&TokenKind::LParen)?;
        let condition = self.parse_expression()?;
        self.expect(&TokenKind::RParen)?;

        let then_branch = self.parse_block()?;

        let else_branch = if self.check(&TokenKind::Else) {
            self.advance();
            Some(self.parse_block()?)
        } else {
            None
        };

        Ok(StmtKind::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn parse_while_statement(&mut self) -> Result<StmtKind, ParseError> {
        self.expect(&TokenKind::LParen)?;
        let condition = self.parse_expression()?;
        self.expect(&TokenKind::RParen)?;

        let body = self.parse_block()?;

        Ok(StmtKind::While { condition, body })
    }

    fn parse_for_update(&mut self) -> Result<Stmt, ParseError> {
        let start = self.current_span().start;
        let expr = self.parse_expression()?;
        let kind = if self.check(&TokenKind::Assign) {
            self.advance();
            let value = self.parse_expression()?;
            StmtKind::Assignment {
                target: expr,
                value,
            }
        } else {
            StmtKind::Expr(expr)
        };
        let end = self.previous_span().end;
        Ok(Stmt {
            kind,
            span: Span::new(start, end),
        })
    }

    fn parse_for_statement(&mut self) -> Result<StmtKind, ParseError> {
        self.expect(&TokenKind::LParen)?;

        let init = Box::new(self.parse_statement()?);

        let condition = self.parse_expression()?;
        self.expect(&TokenKind::Semicolon)?;

        let update = Box::new(self.parse_for_update()?);

        self.expect(&TokenKind::RParen)?;

        let body = self.parse_block()?;

        Ok(StmtKind::For {
            init,
            condition,
            update,
            body,
        })
    }

    fn parse_expression(&mut self) -> Result<Expr, ParseError> {
        self.parse_or_expression()
    }

    fn parse_or_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and_expression()?;

        while self.check(&TokenKind::Or) {
            self.advance();
            let right = self.parse_and_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op: BinOp::Or,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_and_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_bitwise_or_expression()?;

        while self.check(&TokenKind::And) {
            self.advance();
            let right = self.parse_equality_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op: BinOp::And,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_bitwise_or_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_bitwise_and_expression()?;

        while self.check(&TokenKind::BitOr) {
            self.advance();
            let right = self.parse_bitwise_and_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op: BinOp::BitOr,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_bitwise_and_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_equality_expression()?;

        while self.check(&TokenKind::BitAnd) {
            self.advance();
            let right = self.parse_equality_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op: BinOp::BitAnd,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_equality_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_comparison_expression()?;

        while self.check(&TokenKind::EqEq) || self.check(&TokenKind::BangEq) {
            let op = if self.check(&TokenKind::EqEq) {
                self.advance();
                BinOp::Eq
            } else {
                self.advance();
                BinOp::Neq
            };

            let right = self.parse_comparison_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_comparison_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_shift_expression()?;

        while self.check(&TokenKind::Lt)
            || self.check(&TokenKind::Gt)
            || self.check(&TokenKind::Le)
            || self.check(&TokenKind::Ge)
        {
            let op = match self.advance() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::Le => BinOp::Le,
                TokenKind::Ge => BinOp::Ge,
                _ => unreachable!(),
            };

            let right = self.parse_additive_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_shift_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_additive_expression()?;

        while self.check(&TokenKind::Shl) {
            self.advance();
            let right = self.parse_additive_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op: BinOp::Shl,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_additive_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_multiplicative_expression()?;

        while self.check(&TokenKind::Plus) || self.check(&TokenKind::Minus) {
            let op = if self.check(&TokenKind::Plus) {
                self.advance();
                BinOp::Add
            } else {
                self.advance();
                BinOp::Sub
            };

            let right = self.parse_multiplicative_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_multiplicative_expression(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary_expression()?;

        while self.check(&TokenKind::Star)
            || self.check(&TokenKind::Slash)
            || self.check(&TokenKind::Percent)
        {
            let op = match self.advance() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => unreachable!(),
            };

            let right = self.parse_unary_expression()?;
            let span = Span::new(left.span.start, right.span.end);
            left = Expr {
                kind: ExprKind::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            };
        }

        Ok(left)
    }

    fn parse_unary_expression(&mut self) -> Result<Expr, ParseError> {
        if self.check(&TokenKind::Minus) {
            let start = self.current_span().start;
            self.advance();
            let operand = self.parse_unary_expression()?;
            let span = Span::new(start, operand.span.end);
            Ok(Expr {
                kind: ExprKind::UnaryOp {
                    op: UnOp::Neg,
                    operand: Box::new(operand),
                },
                span,
            })
        } else if self.check(&TokenKind::Not) {
            let start = self.current_span().start;
            self.advance();
            let operand = self.parse_unary_expression()?;
            let span = Span::new(start, operand.span.end);
            Ok(Expr {
                kind: ExprKind::UnaryOp {
                    op: UnOp::Not,
                    operand: Box::new(operand),
                },
                span,
            })
        } else {
            let expr = self.parse_primary_expression()?;
            self.parse_postfix_expression(expr)
        }
    }

    fn parse_postfix_expression(&mut self, mut expr: Expr) -> Result<Expr, ParseError> {
        loop {
            if self.check(&TokenKind::Dot) {
                self.advance();
                let start = expr.span.start;
                let member = match self.advance() {
                    TokenKind::Ident(name) => name,
                    other => {
                        return Err(ParseError::Expected {
                            expected: "field or method name".to_string(),
                            found: other,
                            span: self.previous_span(),
                        });
                    }
                };
                if self.check(&TokenKind::LParen) {
                    self.advance();
                    let args = self.parse_argument_list()?;
                    self.expect(&TokenKind::RParen)?;
                    let end = self.previous_span().end;
                    expr = Expr {
                        kind: ExprKind::MethodCall {
                            object: Some(Box::new(expr)),
                            method: member,
                            type_args: Vec::new(),
                            args,
                        },
                        span: Span::new(start, end),
                    };
                } else {
                    let end = self.previous_span().end;
                    expr = Expr {
                        kind: ExprKind::FieldAccess {
                            object: Box::new(expr),
                            field: member,
                        },
                        span: Span::new(start, end),
                    };
                }
            } else if self.check(&TokenKind::LBracket) {
                self.advance();
                let index = self.parse_expression()?;
                self.expect(&TokenKind::RBracket)?;
                let end = self.previous_span().end;
                let start = expr.span.start;
                expr = Expr {
                    kind: ExprKind::ArrayAccess {
                        array: Box::new(expr),
                        index: Box::new(index),
                    },
                    span: Span::new(start, end),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary_expression(&mut self) -> Result<Expr, ParseError> {
        let start = self.current_span().start;

        let kind = match self.advance() {
            TokenKind::IntLiteral(val) => ExprKind::Literal(Literal::Int(val)),
            TokenKind::FloatLiteral(val) => ExprKind::Literal(Literal::Float(val)),
            TokenKind::StringLiteral(val) => ExprKind::Literal(Literal::String(val)),
            TokenKind::CharLiteral(val) => ExprKind::Literal(Literal::Char(val)),
            TokenKind::True => ExprKind::Literal(Literal::Boolean(true)),
            TokenKind::False => ExprKind::Literal(Literal::Boolean(false)),
            TokenKind::Null => ExprKind::Literal(Literal::Null),
            TokenKind::Ident(name) => {
                let mut type_args = Vec::new();
                if self.check(&TokenKind::Lt) {
                    let checkpoint = self.pos;
                    if let Ok(args) = self.try_parse_type_argument_list() {
                        if self.check(&TokenKind::LParen) {
                            type_args = args;
                        } else {
                            self.pos = checkpoint;
                        }
                    }
                }
                if self.check(&TokenKind::LParen) {
                    self.advance();
                    let args = self.parse_argument_list()?;
                    self.expect(&TokenKind::RParen)?;
                    ExprKind::MethodCall {
                        object: None,
                        method: name,
                        type_args,
                        args,
                    }
                } else if !type_args.is_empty() {
                    return Err(ParseError::Expected {
                        expected: "generic method call '('".to_string(),
                        found: self.current().clone(),
                        span: self.current_span(),
                    });
                } else {
                    ExprKind::Variable(name)
                }
            }
            TokenKind::LParen => {
                let expr = self.parse_expression()?;
                self.expect(&TokenKind::RParen)?;
                return self.parse_postfix_expression(expr);
            }
            TokenKind::New => {
                let parsed_type = self.parse_type()?;
                if let Type::Array(ref elem) = parsed_type {
                    if self.check(&TokenKind::LBrace) {
                        self.advance();
                        let mut elements = Vec::new();
                        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                            elements.push(self.parse_expression()?);
                            if !self.check(&TokenKind::RBrace) {
                                self.expect(&TokenKind::Comma)?;
                            }
                        }
                        self.expect(&TokenKind::RBrace)?;
                        ExprKind::ArrayInit {
                            element_type: *elem.clone(),
                            elements,
                        }
                    } else {
                        return Err(ParseError::Expected {
                            expected: "array initializer { ... } after new T[]".to_string(),
                            found: self.current().clone(),
                            span: self.current_span(),
                        });
                    }
                } else if self.check(&TokenKind::LBracket) {
                    self.advance();
                    if self.check(&TokenKind::RBracket) {
                        self.advance();
                        if !self.check(&TokenKind::LBrace) {
                            return Err(ParseError::Expected {
                                expected: "array initializer { ... }".to_string(),
                                found: self.current().clone(),
                                span: self.current_span(),
                            });
                        }
                        self.advance();
                        let mut elements = Vec::new();
                        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
                            elements.push(self.parse_expression()?);
                            if !self.check(&TokenKind::RBrace) {
                                self.expect(&TokenKind::Comma)?;
                            }
                        }
                        self.expect(&TokenKind::RBrace)?;
                        ExprKind::ArrayInit {
                            element_type: parsed_type,
                            elements,
                        }
                    } else {
                        let length = self.parse_expression()?;
                        self.expect(&TokenKind::RBracket)?;
                        ExprKind::ArrayNew {
                            element_type: parsed_type,
                            length: Box::new(length),
                        }
                    }
                } else if self.check(&TokenKind::LParen) {
                    self.advance();
                    let args = self.parse_argument_list()?;
                    self.expect(&TokenKind::RParen)?;
                    ExprKind::InstanceNew {
                        class_type: parsed_type,
                        args,
                    }
                } else {
                    return Err(ParseError::Expected {
                        expected: "array dimension [length] or [] { ... } or constructor '('"
                            .to_string(),
                        found: self.current().clone(),
                        span: self.current_span(),
                    });
                }
            }
            other => {
                return Err(ParseError::Expected {
                    expected: "expression".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        let end = self.previous_span().end;

        Ok(Expr {
            kind,
            span: Span::new(start, end),
        })
    }

    fn parse_argument_list(&mut self) -> Result<Vec<Expr>, ParseError> {
        let mut args = Vec::new();

        while !self.check(&TokenKind::RParen) && !self.is_at_end() {
            args.push(self.parse_expression()?);

            if !self.check(&TokenKind::RParen) {
                self.expect(&TokenKind::Comma)?;
            }
        }

        Ok(args)
    }

    fn parse_type_params(&mut self) -> Result<Vec<TypeParam>, ParseError> {
        if !self.check(&TokenKind::Lt) {
            return Ok(Vec::new());
        }
        self.advance();
        let mut params = Vec::new();
        while !self.check(&TokenKind::Gt) && !self.is_at_end() {
            let start = self.current_span().start;
            let name = match self.advance() {
                TokenKind::Ident(name) => name,
                other => {
                    return Err(ParseError::Expected {
                        expected: "type parameter name".to_string(),
                        found: other,
                        span: self.previous_span(),
                    });
                }
            };
            let mut bounds = Vec::new();
            if self.check(&TokenKind::Extends) {
                self.advance();
                bounds.push(self.parse_type()?);
            }
            let end = self.previous_span().end;
            params.push(TypeParam {
                name,
                bounds,
                span: Span::new(start, end),
            });
            if self.check(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok(params)
    }

    fn expect_closing_angle(&mut self) -> Result<(), ParseError> {
        self.expect(&TokenKind::Gt)
    }

    fn try_parse_type_argument_list(&mut self) -> Result<Vec<Type>, ParseError> {
        let checkpoint = self.pos;
        match self.parse_type_argument_list() {
            Ok(args) => Ok(args),
            Err(e) => {
                self.pos = checkpoint;
                Err(e)
            }
        }
    }

    fn parse_type_argument_list(&mut self) -> Result<Vec<Type>, ParseError> {
        self.expect(&TokenKind::Lt)?;
        let mut args = Vec::new();
        while !self.check(&TokenKind::Gt) && !self.is_at_end() {
            args.push(self.parse_type()?);
            if self.check(&TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok(args)
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        if self.check(&TokenKind::Question) {
            self.advance();
            let mut bound = None;
            let mut is_super = false;
            if self.check(&TokenKind::Extends) {
                self.advance();
                bound = Some(Box::new(self.parse_type()?));
            } else if self.check(&TokenKind::Super) {
                self.advance();
                is_super = true;
                bound = Some(Box::new(self.parse_type()?));
            }
            return Ok(Type::Wildcard { bound, is_super });
        }

        let base_type = match self.advance() {
            TokenKind::Int => Type::Primitive(PrimitiveType::Int),
            TokenKind::Long => Type::Primitive(PrimitiveType::Long),
            TokenKind::Float => Type::Primitive(PrimitiveType::Float),
            TokenKind::Double => Type::Primitive(PrimitiveType::Double),
            TokenKind::Boolean => Type::Primitive(PrimitiveType::Boolean),
            TokenKind::Char => Type::Primitive(PrimitiveType::Char),
            TokenKind::Byte => Type::Primitive(PrimitiveType::Byte),
            TokenKind::Short => Type::Primitive(PrimitiveType::Short),
            TokenKind::String => Type::String,
            TokenKind::Void => Type::Void,
            TokenKind::Ident(name) => Type::Class(name),
            other => {
                return Err(ParseError::Expected {
                    expected: "type".to_string(),
                    found: other,
                    span: self.previous_span(),
                });
            }
        };

        self.parse_type_suffix(base_type)
    }

    fn parse_type_suffix(&mut self, mut ty: Type) -> Result<Type, ParseError> {
        loop {
            if self.check(&TokenKind::Lt) {
                let args = self.parse_type_argument_list()?;
                ty = Type::Parameterized {
                    base: Box::new(ty),
                    args,
                };
                continue;
            }
            if self.check(&TokenKind::LBracket) {
                let bracket = self.pos;
                self.advance();
                if self.check(&TokenKind::RBracket) {
                    self.advance();
                    ty = Type::Array(Box::new(ty));
                    continue;
                }
                self.pos = bracket;
                break;
            }
            break;
        }
        Ok(ty)
    }

    fn parse_annotations(&mut self) -> Result<Vec<Annotation>, ParseError> {
        let mut annotations = Vec::new();

        while self.check(&TokenKind::At) {
            let start = self.current_span().start;
            self.advance();

            let name = match self.advance() {
                TokenKind::Ident(name) => name,
                other => {
                    return Err(ParseError::Expected {
                        expected: "annotation name".to_string(),
                        found: other,
                        span: self.previous_span(),
                    });
                }
            };

            let args = if self.check(&TokenKind::LParen) {
                self.advance();
                let args = self.parse_argument_list()?;
                self.expect(&TokenKind::RParen)?;
                args
            } else {
                Vec::new()
            };

            let end = self.previous_span().end;

            annotations.push(Annotation {
                name,
                args,
                span: Span::new(start, end),
            });
        }

        Ok(annotations)
    }

    fn is_field_declaration(&self) -> bool {
        let mut lookahead = self.pos;
        let mut saw_lparen = false;

        while lookahead < self.tokens.len() {
            match self.tokens[lookahead].kind {
                TokenKind::Public | TokenKind::Private | TokenKind::Protected => {
                    lookahead += 1;
                }
                TokenKind::Static => lookahead += 1,
                TokenKind::LParen => {
                    saw_lparen = true;
                    break;
                }
                TokenKind::Ident(_) => {
                    lookahead += 1;
                    break;
                }
                _ => lookahead += 1,
            }
        }

        if saw_lparen {
            return false;
        }

        lookahead < self.tokens.len() && self.tokens[lookahead].kind == TokenKind::Semicolon
    }

    fn current(&self) -> &TokenKind {
        if self.pos < self.tokens.len() {
            &self.tokens[self.pos].kind
        } else {
            &TokenKind::Eof
        }
    }

    fn current_span(&self) -> Span {
        if self.pos < self.tokens.len() {
            self.tokens[self.pos].span
        } else {
            self.previous_span()
        }
    }

    fn previous_span(&self) -> Span {
        if self.pos == 0 {
            return Span::new(0, 0);
        }
        self.tokens[self.pos - 1].span
    }

    fn advance(&mut self) -> TokenKind {
        let kind = self.current().clone();
        if self.pos < self.tokens.len() && self.current() != &TokenKind::Eof {
            self.pos += 1;
        }
        kind
    }

    fn check(&self, expected: &TokenKind) -> bool {
        std::mem::discriminant(self.current()) == std::mem::discriminant(expected)
    }

    fn expect(&mut self, expected: &TokenKind) -> Result<(), ParseError> {
        if self.check(expected) {
            self.advance();
            Ok(())
        } else {
            Err(ParseError::Expected {
                expected: format!("{expected:?}"),
                found: self.current().clone(),
                span: self.current_span(),
            })
        }
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.tokens.len() || self.current() == &TokenKind::Eof
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_lexer::{Lexer, TokenKind, lex};

    #[test]
    fn test_parse_hello_world() {
        let source = r#"
            public class HelloWorld {
                public static void main(String[] args) {
                    System.out.println("Hello, JZero!");
                }
            }
        "#;

        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();

        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().unwrap();

        assert_eq!(program.classes.len(), 1);
        assert_eq!(program.classes[0].name, "HelloWorld");
        assert_eq!(program.classes[0].methods.len(), 1);
        assert!(program.main_method().is_some());
    }

    #[test]
    fn test_parse_function() {
        let source = r#"
            public static int add(int a, int b) {
                return a + b;
            }
        "#;

        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();

        let mut parser = Parser::new(tokens);
        let program = parser.parse_program().unwrap();

        assert_eq!(program.functions.len(), 1);
        assert_eq!(program.functions[0].name, "add");
        assert_eq!(program.functions[0].params.len(), 2);
    }

    #[test]
    fn parse_source_integration() {
        let src = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;
        let program = parse_source(src).unwrap();
        assert_eq!(program.classes[0].name, "HelloWorld");
    }

    #[test]
    fn parse_phase1_demo() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/phase1-demo/Phase1Demo.java");
        let src = std::fs::read_to_string(path).expect("read demo");
        parse_source(&src).expect("parse phase1 demo");
    }

    #[test]
    fn parse_generic_class_header() {
        let src = r#"
public class Box<T extends Serializable> {
    public static void main(String[] args) {
        System.out.println("ok");
    }
}
"#;
        let program = parse_source(src).unwrap();
        assert_eq!(program.classes[0].type_params.len(), 1);
        assert_eq!(program.classes[0].type_params[0].name, "T");
        assert_eq!(
            program.classes[0].type_params[0].bounds[0],
            Type::Class("Serializable".to_string())
        );
    }

    #[test]
    fn parse_new_int_array_init() {
        let snippet = "new int[] { 1 }";
        let kinds: Vec<_> = lex(snippet)
            .unwrap()
            .into_iter()
            .map(|t| t.kind)
            .filter(|k| *k != TokenKind::Eof)
            .collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::New,
                TokenKind::Int,
                TokenKind::LBracket,
                TokenKind::RBracket,
                TokenKind::LBrace,
                TokenKind::IntLiteral(1),
                TokenKind::RBrace,
            ]
        );
        let src = r#"public class C { static void main() { int[] a = new int[] { 1 }; } }"#;
        parse_source(src).expect("new int[] init");
    }
}
