use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorName};

const SHA256_HEX_LENGTH: usize = 64;

/// The lowercase hex SHA-256 of the original PDF bytes. Parsing rejects anything else,
/// so an id is always safe to use as a directory name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DocumentId(String);

impl DocumentId {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        let normalized = value.trim().to_ascii_lowercase();
        let is_sha256_hex = normalized.len() == SHA256_HEX_LENGTH && normalized.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !is_sha256_hex {
            return Err(AppError::new(ErrorName::DocumentNotFound).with_detail("document id is not a sha256 hex string"));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DocumentId {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<DocumentId> for String {
    fn from(id: DocumentId) -> Self {
        id.0
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    const ALL: [Self; 2] = [Self::Png, Self::Jpeg];

    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// A figure's file name: the first half of the SHA-256 of its bytes, plus the extension. Parsing rejects anything else,
/// so an id is always safe to use as a file name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ImageId(String);

impl ImageId {
    const HASH_BYTES: usize = 16;

    pub fn from_digest(sha256: &[u8], format: ImageFormat) -> Self {
        let hash: String = sha256.iter().take(Self::HASH_BYTES).map(|byte| format!("{byte:02x}")).collect();
        Self(format!("{hash}.{}", format.extension()))
    }

    pub fn parse(value: &str) -> Result<Self, AppError> {
        let is_hash = |hash: &str| hash.len() == Self::HASH_BYTES * 2 && hash.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        let known =
            value.split_once('.').is_some_and(|(hash, extension)| is_hash(hash) && ImageFormat::ALL.iter().any(|format| format.extension() == extension));
        if known { Ok(Self(value.to_string())) } else { Err(AppError::new(ErrorName::ImageNotFound).with_detail("not an image id")) }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn format(&self) -> ImageFormat {
        if self.0.ends_with(ImageFormat::Jpeg.extension()) { ImageFormat::Jpeg } else { ImageFormat::Png }
    }
}

impl TryFrom<String> for ImageId {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<ImageId> for String {
    fn from(id: ImageId) -> Self {
        id.0
    }
}

/// Global, sequential within one document. Used by the audio route, the highlight and the reading position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SentenceId(pub u32);

impl fmt::Display for SentenceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub type BlockId = u32;

/// A voice name as the speech engine knows it (e.g. `af_heart`). Only the engine decides if it exists.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VoiceId(String);

impl VoiceId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VoiceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ExportId(String);

impl ExportId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExportId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_ID: &str = "3F2A000000000000000000000000000000000000000000000000000000000abc";

    #[test]
    fn document_id_is_normalized_to_lowercase() {
        let id = DocumentId::parse(VALID_ID).unwrap();
        assert_eq!(id.as_str(), VALID_ID.to_ascii_lowercase());
    }

    #[test]
    fn document_id_rejects_paths_and_short_values() {
        for bad in ["../etc/passwd", "abc", ""] {
            let error = DocumentId::parse(bad).unwrap_err();
            assert_eq!(error.primary(), ErrorName::DocumentNotFound);
        }
    }

    #[test]
    fn image_ids_are_plain_file_names() {
        let id = ImageId::from_digest(&[0xAB; 32], ImageFormat::Jpeg);
        assert_eq!(id.as_str(), format!("{}.jpg", "ab".repeat(16)));
        assert_eq!((ImageId::parse(id.as_str()).unwrap(), id.format()), (id.clone(), ImageFormat::Jpeg));
        let hash = "0".repeat(32);
        for bad in ["", "../x.png", &format!("{hash}.gif"), &format!("{hash}.png/.."), &format!("{}.png", "A".repeat(32)), &hash] {
            assert!(ImageId::parse(bad).is_err(), "{bad}");
        }
    }
}
