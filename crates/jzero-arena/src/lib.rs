//! Request-scoped bump allocation for the JZero compiler (bumpalo wrapper).
//!
//! Enable `no_std` (disable default `std`) for embedded/minimal runtime builds.

#![cfg_attr(not(feature = "std"), no_std)]

use bumpalo::Bump;

/// Arena allocator freeing all allocations at once when dropped.
pub struct Arena {
    bump: Bump,
}

impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}

impl Arena {
    pub fn new() -> Self {
        Self {
            bump: Bump::new(),
        }
    }

    pub fn alloc<T>(&self, value: T) -> &mut T {
        self.bump.alloc(value)
    }

    pub fn alloc_str(&self, s: &str) -> &str {
        self.bump.alloc_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_alloc() {
        let arena = Arena::new();
        let n = arena.alloc(42u32);
        assert_eq!(*n, 42);
    }
}