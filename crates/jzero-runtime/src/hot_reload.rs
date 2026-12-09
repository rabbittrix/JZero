//! Load JZero AOT shared libraries and swap on reload (Phase 8).

use libloading::{Library, Symbol};
use std::path::{Path, PathBuf};

/// Keeps the previous dylib alive until the next successful reload.
pub struct HotReloadSlot {
    path: PathBuf,
    generation: u64,
    library: Option<Library>,
}

#[derive(Debug, thiserror::Error)]
pub enum HotReloadError {
    #[error("load library: {0}")]
    Load(#[from] libloading::Error),
    #[error("missing symbol `{0}` in {1}")]
    MissingSymbol(String, String),
}

impl HotReloadSlot {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            generation: 0,
            library: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Load or hot-swap the library at `path`. Increments generation on success.
    pub fn reload(&mut self, path: &Path) -> Result<u64, HotReloadError> {
        let library = unsafe { Library::new(path) }?;
        self.path = path.to_path_buf();
        self.generation = self.generation.saturating_add(1);
        self.library = Some(library);
        Ok(self.generation)
    }

    /// Resolve an exported JZero symbol (`ClassName_method`).
    ///
    /// # Safety
    ///
    /// `T` must match the symbol's real function signature in the loaded library.
    pub unsafe fn symbol<T>(&self, name: &str) -> Result<Symbol<'_, T>, HotReloadError> {
        let lib = self
            .library
            .as_ref()
            .expect("HotReloadSlot: call reload() first");
        let sym: Symbol<T> = unsafe { lib.get(name.as_bytes())? };
        Ok(sym)
    }

    /// Convenience for `IngestScoring_smoke`-style `() -> i64` hooks.
    ///
    /// # Safety
    ///
    /// `symbol` must name a `extern "C" fn() -> i64` exported from the loaded dylib.
    pub unsafe fn call_i64_fn(&self, symbol: &str) -> Result<i64, HotReloadError> {
        let func: Symbol<unsafe extern "C" fn() -> i64> = unsafe { self.symbol(symbol)? };
        Ok(unsafe { func() })
    }
}
