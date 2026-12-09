use jzero_lexer::lex;
let s = "new int[] { 1 }";
let t = lex(s).unwrap();
for tok in &t { if tok.kind != jzero_lexer::TokenKind::Eof { println!("{:?}", tok.kind); } }
