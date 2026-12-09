//! Helpers for calling AOT `int[]` scoring hooks from native hosts.

use crate::I32PayloadView;

/// JZero emits `ClassName_method` with the array header pointer in the first argument.
pub type ScoreFn = unsafe extern "C" fn(*const u8) -> i64;

/// `ClassName_action(int score)` lowered to a single `i64` argument.
pub type ActionFn = unsafe extern "C" fn(i64) -> i64;

/// Score a fixed wire payload through a linked AOT `IngestScoring_score`-style symbol.
///
/// # Safety
///
/// `score` must be a valid JZero-exported function that reads an `int[]` header at `ptr`.
pub unsafe fn score_wire_bytes(score: ScoreFn, wire: &[u8]) -> Option<i32> {
    let view = I32PayloadView::from_wire_bytes(wire)?;
    let ptr = view.header_ptr() as *const u8;
    let raw = unsafe { score(ptr) };
    Some(raw as i32)
}

/// Score an in-memory `i32` word slice (Kafka consume path).
///
/// # Safety
///
/// `score` must be a valid JZero-exported function for the payload layout in `words`.
pub unsafe fn score_i32_words(score: ScoreFn, words: &[i32]) -> i32 {
    let view = I32PayloadView::from_element_words(words);
    let ptr = view.header_ptr() as *const u8;
    let raw = unsafe { score(ptr) };
    raw as i32
}

/// Map a risk score through a linked `ClassName_action` symbol.
///
/// # Safety
///
/// `action` must be a valid JZero-exported `ClassName_action` hook.
pub unsafe fn action_for_score(action: ActionFn, score: i32) -> i32 {
    let raw = unsafe { action(score as i64) };
    raw as i32
}
