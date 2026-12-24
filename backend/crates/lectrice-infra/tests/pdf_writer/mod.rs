#![allow(dead_code)]

//! Writes small PDFs with invented content for the tests, with full control over what is drawn where and in which order.
//! Coordinates are PDF points from the bottom-left corner; text is Helvetica, labels of drawings can be Times.

use std::fmt::Write as _;

pub const WIDTH: f32 = 612.0;
pub const HEIGHT: f32 = 792.0;
const FIRST_FREE_OBJECT: usize = 5;

#[derive(Default, Clone)]
pub struct PageDrawing {
    content: String,
    rotate: u16,
    images: Vec<usize>,
}

impl PageDrawing {
    pub fn text(&mut self, x: f32, y: f32, size: f32, text: &str) -> &mut Self {
        writeln!(self.content, "BT /F1 {size} Tf {x} {y} Td ({text}) Tj ET").unwrap();
        self
    }

    /// Text in a second typeface, as drawing programs set their labels.
    pub fn label(&mut self, x: f32, y: f32, size: f32, text: &str) -> &mut Self {
        writeln!(self.content, "BT /F2 {size} Tf {x} {y} Td ({text}) Tj ET").unwrap();
        self
    }

    /// One piece of text with white space of so many points after each part.
    pub fn spaced_text(&mut self, x: f32, y: f32, size: f32, parts: &[(&str, f32)]) -> &mut Self {
        let items: String = parts.iter().map(|(text, gap)| format!("({text}) {} ", -gap * 1000.0 / size)).collect();
        writeln!(self.content, "BT /F1 {size} Tf {x} {y} Td [{items}] TJ ET").unwrap();
        self
    }

    /// Text turned counterclockwise by `degrees`.
    pub fn turned_text(&mut self, degrees: f32, x: f32, y: f32, size: f32, text: &str) -> &mut Self {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        writeln!(self.content, "BT /F1 {size} Tf {cosine} {sine} {} {cosine} {x} {y} Tm ({text}) Tj ET", -sine).unwrap();
        self
    }

    pub fn lines(&mut self, x: f32, top: f32, size: f32, lines: &[String]) -> &mut Self {
        for (row, line) in lines.iter().enumerate() {
            self.text(x, top - row as f32 * size * 1.2, size, line);
        }
        self
    }

    pub fn box_outline(&mut self, x: f32, y: f32, width: f32, height: f32) -> &mut Self {
        writeln!(self.content, "{x} {y} {width} {height} re S").unwrap();
        self
    }

    pub fn line(&mut self, from: (f32, f32), to: (f32, f32)) -> &mut Self {
        writeln!(self.content, "{} {} m {} {} l S", from.0, from.1, to.0, to.1).unwrap();
        self
    }

    /// `image` is the number `PdfWriter::image` gave.
    pub fn image(&mut self, image: usize, x: f32, y: f32, width: f32, height: f32) -> &mut Self {
        writeln!(self.content, "q {width} 0 0 {height} {x} {y} cm /I{image} Do Q").unwrap();
        self.images.push(image);
        self
    }

    /// Turns everything drawn so far, and has `/Rotate` turn it back: the reader sees an upright page.
    pub fn stored_turned(&mut self, rotate: u16) -> &mut Self {
        let matrix = match rotate {
            90 => format!("0 1 -1 0 {HEIGHT} 0"),
            180 => format!("-1 0 0 -1 {WIDTH} {HEIGHT}"),
            270 => format!("0 -1 1 0 0 {WIDTH}"),
            _ => "1 0 0 1 0 0".into(),
        };
        self.content = format!("{matrix} cm\n{}", self.content);
        self.rotate = rotate;
        self
    }
}

#[derive(Default)]
pub struct PdfWriter {
    pages: Vec<PageDrawing>,
    images: Vec<String>,
}

impl PdfWriter {
    /// An RGB image whose colours run from dark to light, so it is not one flat colour.
    pub fn image(&mut self, width: usize, height: usize, shade: u8) -> usize {
        let hex: String = (0..width * height).map(|pixel| format!("{:02x}{shade:02x}40", (pixel * 255 / (width * height)) as u8)).collect();
        self.raw_image(width, height, &hex)
    }

    /// `hex` may hold less data than the size claims.
    pub fn raw_image(&mut self, width: usize, height: usize, hex: &str) -> usize {
        self.images.push(format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
            hex.len() + 1
        ));
        self.images.len() - 1
    }

    pub fn page(&mut self, draw: impl FnOnce(&mut PageDrawing)) -> &mut Self {
        let mut page = PageDrawing::default();
        draw(&mut page);
        self.pages.push(page);
        self
    }

    pub fn finish(&self) -> Vec<u8> {
        let first_page = FIRST_FREE_OBJECT + self.images.len();
        let page_id = |index: usize| first_page + index * 2;
        let kids: String = (0..self.pages.len()).map(|index| format!("{} 0 R ", page_id(index))).collect();
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", self.pages.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>".to_string(),
        ];
        objects.extend(self.images.iter().cloned());
        for (index, page) in self.pages.iter().enumerate() {
            let images: String = page.images.iter().map(|image| format!("/I{image} {} 0 R ", FIRST_FREE_OBJECT + image)).collect();
            let (width, height) = if page.rotate % 180 == 0 { (WIDTH, HEIGHT) } else { (HEIGHT, WIDTH) };
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Rotate {} /Contents {} 0 R /Resources << /Font << /F1 3 0 R /F2 4 0 R >> /XObject << {images}>> >> >>",
                page.rotate,
                page_id(index) + 1
            ));
            objects.push(format!("<< /Length {} >>\nstream\n{}\nendstream", page.content.len(), page.content));
        }
        assemble(&objects)
    }
}

/// A PDF file of these objects, numbered from 1; the first is the catalog.
pub fn assemble(objects: &[String]) -> Vec<u8> {
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        write!(pdf, "{} 0 obj\n{body}\nendobj\n", index + 1).unwrap();
    }
    let xref = pdf.len();
    write!(pdf, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).unwrap();
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").unwrap();
    }
    write!(pdf, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).unwrap();
    pdf.into_bytes()
}

const WORDS: [&str; 24] = [
    "lantern", "garden", "river", "quiet", "copper", "window", "basket", "meadow", "bridge", "kettle", "orchard", "velvet", "harbor", "paper", "winter",
    "candle", "marble", "thunder", "pocket", "silver", "ladder", "compass", "pillow", "signal",
];

/// `count` lines of invented running text, at most `chars` long, the same for the same `seed`. The first starts with a
/// capital and the last ends with a full stop.
pub fn prose(seed: usize, count: usize, chars: usize) -> Vec<String> {
    let mut state = seed as u64 * 7919 + 17;
    let mut next_word = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        WORDS[(state >> 33) as usize % WORDS.len()]
    };
    let mut lines: Vec<String> = (0..count)
        .map(|_| {
            let mut line = next_word().to_string();
            loop {
                let word = next_word();
                if line.len() + word.len() + 1 > chars {
                    break line;
                }
                line = format!("{line} {word}");
            }
        })
        .collect();
    if let Some(first) = lines.first_mut() {
        first[..1].make_ascii_uppercase();
    }
    if let Some(last) = lines.last_mut() {
        last.push('.');
    }
    lines
}
