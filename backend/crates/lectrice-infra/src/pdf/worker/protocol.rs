//! What the app and the PDF worker say to each other (`docs/2026-12-21-pdf-process-spec.md` §3): frames of
//! `[version][kind][length u32 LE][payload]`, each kind with its own size cap that is checked before anything is
//! allocated for the payload.

use std::fmt;
use std::io::{self, Read, Write};

use lectrice_domain::{BoundingBox, FigureRegion, ImageFormat};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const VERSION: u8 = 3;
const HEADER_BYTES: usize = 6;
const MIB: usize = 1024 * 1024;
/// How much of a payload is in memory while it goes from its source into the pipe.
const COPY_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Job,
    Pdf,
    Content,
    Image,
    Done,
    Error,
}

impl FrameKind {
    const ALL: [Self; 6] = [Self::Job, Self::Pdf, Self::Content, Self::Image, Self::Done, Self::Error];

    const fn byte(self) -> u8 {
        match self {
            Self::Job => 1,
            Self::Pdf => 2,
            Self::Content => 3,
            Self::Image => 4,
            Self::Done => 5,
            Self::Error => 6,
        }
    }

    fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.byte() == byte)
    }

    /// The largest payload of this kind either side accepts.
    pub const fn cap(self) -> usize {
        match self {
            Self::Job => 16 * MIB,
            // The upload limit is 200 MB.
            Self::Pdf => 512 * MIB,
            // About twice the most that `PdfLimits` lets a worker read: 20 million characters in a million texts.
            Self::Content => 256 * MIB,
            // A 5-megapixel PNG is under 16 MB.
            Self::Image => 64 * MIB,
            Self::Done => 0,
            Self::Error => 64 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    /// What was to be sent could not be read.
    Source(io::Error),
    /// The other side closed before a frame began.
    Closed,
    Truncated,
    Version(u8),
    UnexpectedKind(u8),
    TooLarge {
        kind: FrameKind,
        length: usize,
    },
    Undecodable(&'static str),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "pipe: {error}"),
            Self::Source(error) => write!(f, "source: {error}"),
            Self::Closed => f.write_str("closed"),
            Self::Truncated => f.write_str("frame cut short"),
            Self::Version(version) => write!(f, "protocol version {version}, expected {VERSION}"),
            Self::UnexpectedKind(kind) => write!(f, "unexpected frame kind {kind}"),
            Self::TooLarge { kind, length } => write!(f, "{kind:?} frame of {length} bytes is over its cap"),
            Self::Undecodable(what) => write!(f, "undecodable {what}"),
        }
    }
}

impl std::error::Error for FrameError {}

impl From<io::Error> for FrameError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn write_frame(output: &mut dyn Write, kind: FrameKind, payload: &[u8]) -> Result<(), FrameError> {
    write_header(output, kind, payload.len())?;
    output.write_all(payload)?;
    Ok(())
}

/// [`write_frame`] with the next `length` bytes of `source`, which are never in memory together.
pub fn write_frame_from(output: &mut dyn Write, kind: FrameKind, source: &mut dyn Read, length: u64) -> Result<(), FrameError> {
    let mut left = usize::try_from(length).unwrap_or(usize::MAX);
    write_header(output, kind, left)?;
    let mut block = vec![0; COPY_BYTES.min(left)];
    while left > 0 {
        let size = left.min(COPY_BYTES);
        source.read_exact(&mut block[..size]).map_err(FrameError::Source)?;
        output.write_all(&block[..size])?;
        left -= size;
    }
    Ok(())
}

fn write_header(output: &mut dyn Write, kind: FrameKind, payload_bytes: usize) -> Result<(), FrameError> {
    let too_large = || FrameError::TooLarge { kind, length: payload_bytes };
    let length = u32::try_from(payload_bytes).ok().filter(|_| payload_bytes <= kind.cap()).ok_or_else(too_large)?;
    let mut header = [0; HEADER_BYTES];
    header[0] = VERSION;
    header[1] = kind.byte();
    header[2..].copy_from_slice(&length.to_le_bytes());
    output.write_all(&header)?;
    Ok(())
}

/// The next frame, which must be one of `expected`.
pub fn read_frame(input: &mut dyn Read, expected: &[FrameKind]) -> Result<(FrameKind, Vec<u8>), FrameError> {
    read_frame_up_to(input, expected, usize::MAX)
}

/// [`read_frame`] where even a kind that may be larger holds at most `max_bytes`.
pub fn read_frame_up_to(input: &mut dyn Read, expected: &[FrameKind], max_bytes: usize) -> Result<(FrameKind, Vec<u8>), FrameError> {
    let mut header = [0; HEADER_BYTES];
    let mut filled = 0;
    while filled < HEADER_BYTES {
        match input.read(&mut header[filled..]) {
            Ok(0) if filled == 0 => return Err(FrameError::Closed),
            Ok(0) => return Err(FrameError::Truncated),
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
    if header[0] != VERSION {
        return Err(FrameError::Version(header[0]));
    }
    let kind = FrameKind::from_byte(header[1]).filter(|kind| expected.contains(kind)).ok_or(FrameError::UnexpectedKind(header[1]))?;
    let length = usize::try_from(u32::from_le_bytes([header[2], header[3], header[4], header[5]])).unwrap_or(usize::MAX);
    if length > kind.cap().min(max_bytes) {
        return Err(FrameError::TooLarge { kind, length });
    }
    // Grows with what really arrives, so a header that only claims a large payload costs nothing.
    let mut payload = Vec::new();
    input.take(length as u64).read_to_end(&mut payload)?;
    if payload.len() != length {
        return Err(FrameError::Truncated);
    }
    Ok((kind, payload))
}

pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, FrameError> {
    postcard::to_stdvec(value).map_err(|_| FrameError::Undecodable("message"))
}

pub fn decode<T: DeserializeOwned>(payload: &[u8], what: &'static str) -> Result<T, FrameError> {
    postcard::from_bytes(payload).map_err(|_| FrameError::Undecodable(what))
}

/// The one job of a worker. The PDF follows in its own frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Job {
    ReadText {
        max_pages: u64,
        max_chars: u64,
        max_page_texts: u64,
        max_texts: u64,
        max_duration_ms: u64,
    },
    RenderFigures {
        regions: Vec<Region>,
        budget_ms: u64,
    },
    /// One `Image` frame and `Done`. There is nothing to stop between: the app ends the worker when its time is over.
    RenderPage {
        page_index: u32,
        max_side: u32,
    },
}

/// A [`FigureRegion`] on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pdf_page: u32,
    bbox: [f32; 4],
    quarter_turns: u8,
    column_share: f32,
}

impl From<&FigureRegion> for Region {
    fn from(region: &FigureRegion) -> Self {
        let BoundingBox { left, bottom, right, top } = region.bbox;
        Self { pdf_page: region.pdf_page, bbox: [left, bottom, right, top], quarter_turns: region.quarter_turns, column_share: region.column_share }
    }
}

impl From<Region> for FigureRegion {
    fn from(region: Region) -> Self {
        let [left, bottom, right, top] = region.bbox;
        Self {
            pdf_page: region.pdf_page,
            bbox: BoundingBox { left, bottom, right, top },
            quarter_turns: region.quarter_turns,
            column_share: region.column_share,
        }
    }
}

/// The worker's error: a registry name and a detail for the log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerError {
    pub name: String,
    pub detail: String,
}

/// The fixed head of an `Image` frame; the encoded bytes follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageHead {
    pub index: u32,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

const PNG: u8 = 0;
const JPEG: u8 = 1;

impl ImageHead {
    pub const BYTES: usize = 13;

    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        bytes[..4].copy_from_slice(&self.index.to_le_bytes());
        bytes[4] = match self.format {
            ImageFormat::Png => PNG,
            ImageFormat::Jpeg => JPEG,
        };
        bytes[5..9].copy_from_slice(&self.width.to_le_bytes());
        bytes[9..].copy_from_slice(&self.height.to_le_bytes());
        bytes
    }

    /// The head and the encoded bytes after it.
    pub fn split(payload: &[u8]) -> Result<(Self, &[u8]), FrameError> {
        let (head, bytes) = payload.split_at_checked(Self::BYTES).ok_or(FrameError::Undecodable("image head"))?;
        let word = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let format = match head[4] {
            PNG => ImageFormat::Png,
            JPEG => ImageFormat::Jpeg,
            _ => return Err(FrameError::Undecodable("image format")),
        };
        Ok((Self { index: word(0), format, width: word(5), height: word(9) }, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_reads_back_as_written() {
        let mut pipe = Vec::new();
        write_frame(&mut pipe, FrameKind::Error, b"abc").unwrap();
        write_frame(&mut pipe, FrameKind::Done, b"").unwrap();
        let mut input = pipe.as_slice();
        assert_eq!(read_frame(&mut input, &[FrameKind::Error]).unwrap(), (FrameKind::Error, b"abc".to_vec()));
        assert_eq!(read_frame(&mut input, &[FrameKind::Done]).unwrap(), (FrameKind::Done, Vec::new()));
        assert!(matches!(read_frame(&mut input, &[FrameKind::Done]), Err(FrameError::Closed)));
    }

    #[test]
    fn a_frame_of_another_version_or_kind_is_refused() {
        let mut pipe = Vec::new();
        write_frame(&mut pipe, FrameKind::Content, b"x").unwrap();
        assert!(matches!(read_frame(&mut pipe.as_slice(), &[FrameKind::Image]), Err(FrameError::UnexpectedKind(3))));
        pipe[0] = 9;
        assert!(matches!(read_frame(&mut pipe.as_slice(), &[FrameKind::Content]), Err(FrameError::Version(9))));
        assert!(matches!(read_frame(&mut [VERSION, 77, 0, 0, 0, 0].as_slice(), &[FrameKind::Content]), Err(FrameError::UnexpectedKind(77))));
    }

    #[test]
    fn a_length_over_the_cap_is_refused_before_the_payload_is_read() {
        let mut header = vec![VERSION, FrameKind::Error.byte()];
        header.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(read_frame(&mut header.as_slice(), &[FrameKind::Error]), Err(FrameError::TooLarge { kind: FrameKind::Error, .. })));
        assert!(matches!(write_frame(&mut Vec::new(), FrameKind::Done, b"x"), Err(FrameError::TooLarge { .. })));
    }

    #[test]
    fn a_smaller_cap_of_the_caller_counts() {
        let mut pipe = Vec::new();
        write_frame(&mut pipe, FrameKind::Image, b"abcdef").unwrap();
        assert!(read_frame_up_to(&mut pipe.as_slice(), &[FrameKind::Image], 6).is_ok());
        assert!(matches!(read_frame_up_to(&mut pipe.as_slice(), &[FrameKind::Image], 5), Err(FrameError::TooLarge { length: 6, .. })));
    }

    #[test]
    fn a_payload_copied_from_a_source_makes_the_same_frame() {
        for length in [0, 5, COPY_BYTES, COPY_BYTES * 2 + 7] {
            let payload: Vec<u8> = (0..length).map(|index| index as u8).collect();
            let (mut whole, mut copied) = (Vec::new(), Vec::new());
            write_frame(&mut whole, FrameKind::Pdf, &payload).unwrap();
            write_frame_from(&mut copied, FrameKind::Pdf, &mut payload.as_slice(), length as u64).unwrap();
            assert!(whole == copied, "{length} bytes");
        }
    }

    #[test]
    fn a_source_shorter_than_it_said_or_over_the_cap_is_an_error() {
        let send = |length| write_frame_from(&mut Vec::new(), FrameKind::Pdf, &mut b"abc".as_slice(), length);
        assert!(matches!(send(4), Err(FrameError::Source(_))));
        assert!(matches!(send(u64::MAX), Err(FrameError::TooLarge { .. })));
    }

    #[test]
    fn a_frame_cut_short_is_an_error() {
        let mut pipe = Vec::new();
        write_frame(&mut pipe, FrameKind::Error, b"abcdef").unwrap();
        for cut in [3, pipe.len() - 1] {
            assert!(matches!(read_frame(&mut &pipe[..cut], &[FrameKind::Error]), Err(FrameError::Truncated)), "cut at {cut}");
        }
    }

    #[test]
    fn an_image_head_reads_back_and_a_short_or_unknown_one_is_refused() {
        let head = ImageHead { index: 7, format: ImageFormat::Jpeg, width: 640, height: 480 };
        let mut payload = head.to_bytes().to_vec();
        payload.extend_from_slice(b"jpeg");
        assert_eq!(ImageHead::split(&payload).unwrap(), (head, b"jpeg".as_slice()));
        assert!(ImageHead::split(&payload[..5]).is_err());
        payload[4] = 200;
        assert!(ImageHead::split(&payload).is_err());
    }

    #[test]
    fn a_job_and_a_region_survive_the_wire() {
        let region = FigureRegion { pdf_page: 3, bbox: BoundingBox { left: 1.0, bottom: 2.0, right: 3.0, top: 4.0 }, quarter_turns: 1, column_share: 0.5 };
        let job = Job::RenderFigures { regions: vec![Region::from(&region)], budget_ms: 10 };
        let Job::RenderFigures { regions, .. } = decode::<Job>(&encode(&job).unwrap(), "job").unwrap() else { panic!("not a render job") };
        assert_eq!(FigureRegion::from(regions[0]), region);
    }
}
