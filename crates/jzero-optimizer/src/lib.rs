//! Optimization pass pipeline for the JZero compiler (stubs for Phase 1).

use jzero_ir::Module;

#[derive(Debug, Default)]
pub struct OptPipeline {
    pub dead_code_elim: bool,
}

impl OptPipeline {
    pub fn phase1() -> Self {
        Self {
            dead_code_elim: true,
        }
    }

    pub fn phase2() -> Self {
        Self::phase1()
    }

    pub fn phase3() -> Self {
        Self::phase1()
    }

    /// Phase 7 placeholder — profile-guided IR tuning lands here.
    pub fn phase7() -> Self {
        Self::phase1()
    }

    pub fn run(&self, mut module: Module) -> Module {
        if self.dead_code_elim {
            module = dead_code_elimination(module);
        }
        module
    }
}

pub fn dead_code_elimination(module: Module) -> Module {
    module
}

/// Build Phase 2 memory metadata (arenas, `@ZeroCopy` params) from the AST.
pub fn escape_analysis(program: &jzero_ast::Program) -> jzero_types::MemoryPlan {
    jzero_types::plan_memory(program)
}
