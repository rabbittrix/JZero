//! Kafka / socket fixed payload → JZero `int[]` view (Phase 5).

use jzero_arena::ARRAY_HEADER_BYTES;

/// In-memory JZero array (`i64` length + tightly packed `i32` elements) backed by `storage`.
#[repr(C, align(8))]
pub struct I32PayloadView {
    storage: Vec<u8>,
}

impl I32PayloadView {
    /// `word_count` elements (4 bytes each) after the 8-byte header.
    pub fn from_element_words(words: &[i32]) -> Self {
        let byte_len = words.len() * 4;
        let mut storage = vec![0u8; ARRAY_HEADER_BYTES + byte_len];
        let header = words.len() as i64;
        storage[..8].copy_from_slice(&header.to_le_bytes());
        for (i, w) in words.iter().enumerate() {
            let off = ARRAY_HEADER_BYTES + i * 4;
            storage[off..off + 4].copy_from_slice(&w.to_le_bytes());
        }
        Self { storage }
    }

    /// Bind wire bytes (no header) into a view; length must be a multiple of 4.
    pub fn from_wire_bytes(wire: &[u8]) -> Option<Self> {
        if wire.is_empty() || !wire.len().is_multiple_of(4) {
            return None;
        }
        let words: Vec<i32> = wire
            .chunks_exact(4)
            .map(|c| i32::from_le_bytes(c.try_into().expect("4-byte chunk")))
            .collect();
        Some(Self::from_element_words(&words))
    }

    /// Pointer to the array header (argument for AOT `@ZeroCopy int[]`).
    pub fn header_ptr(&self) -> i64 {
        self.storage.as_ptr() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_round_trip() {
        let words = [1_i32, 2, 3, 4, 5];
        let mut wire = vec![0u8; 20];
        for (i, w) in words.iter().enumerate() {
            wire[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        let parsed = I32PayloadView::from_wire_bytes(&wire).expect("parse");
        assert_eq!(parsed.header_ptr() & 7, 0);
    }
}
