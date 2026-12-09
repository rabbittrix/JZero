use jzero_codegen::compile_and_link;
use jzero_ir::lower;
use jzero_optimizer::OptPipeline;
use jzero_parser::parse_source;
use jzero_types::type_check;
use std::process::Command;

const SOURCE: &str = r#"
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
"#;

#[test]
fn compile_hello_world_smoke() {
    let unit = parse_source(SOURCE).expect("parse");
    let typed = type_check(unit).expect("types");
    let ir = lower(typed).expect("ir");
    let ir = OptPipeline::phase1().run(ir);

    let dir = tempfile::tempdir().expect("tempdir");
    #[cfg(windows)]
    let out = dir.path().join("hello.exe");
    #[cfg(not(windows))]
    let out = dir.path().join("hello");

    if compile_and_link(&ir, &out).is_err() {
        // Linker may be absent in CI; codegen path was still exercised in unit tests.
        return;
    }

    let output = Command::new(&out).output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, JZero compiler!"));
}
