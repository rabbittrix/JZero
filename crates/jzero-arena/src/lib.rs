//! Request-scoped bump allocation and zero-copy buffer views for JZero.
//!
//! Array values in generated code use an 8-byte header (little-endian element count)
//! followed by tightly packed elements — same layout as `emit.rs` / Kafka ingest wire views.

#![cfg_attr(not(feature = "std"), no_std)]

use bumpalo::Bump;

/// Bytes reserved before array element data (i64 length at offset 0).
pub const ARRAY_HEADER_BYTES: usize = 8;

/// Default per-method arena capacity when `@ArenaScope` is used (stack slot in AOT for now).
pub const ARENA_SCOPE_BYTES: usize = 4096;

/// Bump allocator freeing all allocations when dropped.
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

/// Zero-copy view over the JZero array header layout (`len` + elements).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferView {
    ptr: *const u8,
}

impl BufferView {
    /// `ptr` must point at the array header (length word), not the first element.
    ///
    /// # Safety
    /// `ptr` must be valid for reads for `ARRAY_HEADER_BYTES + len * elem_size` bytes.
    pub unsafe fn from_array_header(ptr: *const u8) -> Self {
        Self { ptr }
    }

    pub fn as_ptr(&self) -> *const u8 {
        self.ptr
    }

    /// Element count stored in the header.
    ///
    /// # Safety
    /// `self` must have been built from a valid array header pointer.
    pub fn len_i32_elements(&self) -> i32 {
        unsafe { core::ptr::read_unaligned(self.ptr.cast::<i32>()) }
    }

    /// Read one `i32` element.
    ///
    /// # Safety
    /// `self` must be valid; `index` must be in `0..len_i32_elements()`.
    pub fn get_i32(&self, index: usize) -> i32 {
        let base = unsafe { self.ptr.add(ARRAY_HEADER_BYTES).cast::<i32>() };
        unsafe { core::ptr::read_unaligned(base.add(index)) }
    }
}

/// Inline bump region used by the AOT `@ArenaScope` lowering (stack-allocated byte slab).
#[derive(Debug)]
pub struct BumpRegion<'buf> {
    bytes: &'buf mut [u8],
    /// Next free byte offset from the start of `bytes` (after arena cursor word).
    cursor: usize,
}

impl<'buf> BumpRegion<'buf> {
    pub fn new(bytes: &'buf mut [u8]) -> Self {
        const CURSOR_START: usize = ARRAY_HEADER_BYTES;
        if bytes.len() >= CURSOR_START {
            bytes[..ARRAY_HEADER_BYTES].copy_from_slice(&(CURSOR_START as u64).to_le_bytes());
        }
        Self {
            bytes,
            cursor: CURSOR_START,
        }
    }

    /// Allocate `len` elements of `elem_size` bytes using the array header layout.
    pub fn alloc_array(&mut self, elem_size: usize, len: usize) -> Option<BufferView> {
        let need = ARRAY_HEADER_BYTES.checked_add(elem_size.checked_mul(len)?)?;
        let end = self.cursor.checked_add(need)?;
        if end > self.bytes.len() {
            return None;
        }
        let ptr = unsafe { self.bytes.as_mut_ptr().add(self.cursor) };
        self.cursor = end;
        unsafe {
            core::ptr::write_unaligned(ptr.cast::<i32>(), len as i32);
            Some(BufferView::from_array_header(ptr))
        }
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

    #[test]
    fn bump_region_array_layout() {
        let mut slab = [0u8; 128];
        let mut region = BumpRegion::new(&mut slab);
        let view = region.alloc_array(4, 3).expect("alloc");
        unsafe {
            assert_eq!(view.len_i32_elements(), 3);
            let p = view.as_ptr().add(ARRAY_HEADER_BYTES) as *mut i32;
            core::ptr::write_unaligned(p, 10);
            core::ptr::write_unaligned(p.add(1), 20);
            core::ptr::write_unaligned(p.add(2), 30);
        }
        assert_eq!(view.get_i32(1), 20);
    }
}