//! Phase 2 memory plan: `@ArenaScope`, `@ZeroCopy`, and escape hints.

use hashbrown::HashMap;
use jzero_ast::{Function, Program};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscapeClass {
    /// Never leaves the declaring function (stack or arena bump OK).
    Local,
    /// Passed to a `@ZeroCopy` callee — address forwarded, no copy.
    ZeroCopyArg,
    /// Returned or stored — not supported in Phase 2 subset yet.
    Escapes,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MethodMemory {
    pub arena_scoped: bool,
    /// Parameter indices annotated `@ZeroCopy` (int[] views).
    pub zero_copy_params: Vec<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryPlan {
    /// Key: `ClassName_method` or `main`.
    pub methods: HashMap<String, MethodMemory>,
}

/// Phase 2 escape rule: array actuals may only flow into `@ZeroCopy` parameters.
pub fn verify_zero_copy_call(
    callee: &str,
    arg_index: usize,
    arg_is_array: bool,
    plan: &MemoryPlan,
    class_method_key: &str,
) -> bool {
    if !arg_is_array {
        return true;
    }
    plan.methods
        .get(class_method_key)
        .or_else(|| plan.methods.get(callee))
        .is_some_and(|m| m.zero_copy_params.contains(&arg_index))
}

pub fn plan_memory(program: &Program) -> MemoryPlan {
    let mut plan = MemoryPlan::default();
    let class_name = program.classes.first().map(|c| c.name.as_str());
    for f in &program.functions {
        let link = link_name(None, f);
        plan.methods.insert(link, method_plan(f));
    }
    if let Some(class) = program.classes.first() {
        for m in &class.methods {
            let link = link_name(class_name, m);
            plan.methods.insert(link, method_plan(m));
        }
    }
    plan
}

fn method_plan(function: &Function) -> MethodMemory {
    let arena_scoped = has_ann(&function.annotations, "ArenaScope");
    let mut zero_copy_params = Vec::new();
    for (i, p) in function.params.iter().enumerate() {
        if has_ann(&p.annotations, "ZeroCopy") {
            zero_copy_params.push(i);
        }
    }
    MethodMemory {
        arena_scoped,
        zero_copy_params,
    }
}

fn has_ann(
    anns: &[jzero_ast::Annotation],
    name: &str,
) -> bool {
    anns.iter().any(|a| a.name == name)
}

fn link_name(class: Option<&str>, function: &Function) -> String {
    let is_main = function.name == "main"
        && function.is_static
        && function.return_type == jzero_ast::Type::Void;
    if is_main {
        return "main".to_string();
    }
    match class {
        Some(c) => format!("{c}_{}", function.name),
        None => function.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jzero_parser::parse_source;

    #[test]
    fn plan_finds_arena_and_zero_copy() {
        let src = r#"
public class Demo {
  @ArenaScope
  public static void main(String[] args) {
    System.out.println("x");
  }
  public static int score(@ZeroCopy int[] buf) {
    return 1;
  }
}
"#;
        let program = parse_source(src).expect("parse");
        let plan = plan_memory(&program);
        let main = plan.methods.get("main").expect("main");
        assert!(main.arena_scoped);
        let score = plan.methods.get("Demo_score").expect("score");
        assert!(score.zero_copy_params.contains(&0));
    }
}