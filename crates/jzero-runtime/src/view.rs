//! Phase 2 C ABI helpers for external buffer binding (optional link from native hosts).

use jzero_arena::ARRAY_HEADER_BYTES;

/// Fill a JZero array header+body at `dest` from `src` (`byte_len` must be a multiple of 4).
///
/// # Safety
/// `dest` must have room for `ARRAY_HEADER_BYTES + byte_len` bytes; `src` must be valid for reads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jzero_bind_i32_payload(
    dest: *mut u8,
    src: *const u8,
    byte_len: i32,
) {
    if byte_len <= 0 || byte_len % 4 != 0 {
        return;
    }
    let words = byte_len as i64 / 4;
    unsafe {
        core::ptr::write_unaligned(dest.cast::<i64>(), words);
        core::ptr::copy_nonoverlapping(src, dest.add(ARRAY_HEADER_BYTES), byte_len as usize);
    }
}