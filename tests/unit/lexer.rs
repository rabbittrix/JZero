use jzero_lexer::{TokenKind, lex};

#[test]
fn keywords() {
    let t = lex("public class void").unwrap();
    assert_eq!(t[0].kind, TokenKind::Public);
    assert_eq!(t[1].kind, TokenKind::Class);
    assert_eq!(t[2].kind, TokenKind::Void);
}
