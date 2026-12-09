use criterion::{Criterion, black_box, criterion_group, criterion_main};
use jzero_lexer::lex;

const HELLO_WORLD: &str = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;

fn bench_lex(c: &mut Criterion) {
    c.bench_function("lex_hello_world", |b| {
        b.iter(|| lex(black_box(HELLO_WORLD)).unwrap())
    });
}

criterion_group!(benches, bench_lex);
criterion_main!(benches);
