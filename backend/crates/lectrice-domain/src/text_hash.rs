//! A short name for a sentence's text, so a sentence can be found again without storing what it says.

const HASH_HEX_DIGITS: usize = 8;
const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

/// FNV-1a 32 of the lowercased text with whitespace collapsed, as 8 hex digits. Two texts can share one, so whoever looks
/// a sentence up by it also needs to know roughly where it is.
pub fn text_hash(text: &str) -> String {
    format!("{:08x}", hash_of(text))
}

/// The number that [`text_hash`] writes out.
pub(crate) fn hash_of(text: &str) -> u32 {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    normalized.bytes().fold(FNV_OFFSET, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME))
}

/// Whether [`text_hash`] can have made it.
pub fn is_text_hash(hash: &str) -> bool {
    hash.len() == HASH_HEX_DIGITS && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
}
