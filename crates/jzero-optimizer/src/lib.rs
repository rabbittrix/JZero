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

pub fn escape_analysis(_module: &Module) -> () {
    // Phase 2
}