//! Whether a glyph draws nothing, from its own record alone. A glyph made of other glyphs or of shared subroutines counts as
//! drawn, so the answer takes the same small work for every font, and a letter is never taken for blank by mistake.

const LONG_OFFSETS: i16 = 1;
const CHAR_STRINGS: u8 = 17;
const ESCAPE: u8 = 12;
const REAL_NUMBER: u8 = 30;
const END_CHAR: u8 = 14;
/// `vmoveto`, `rmoveto` and `hmoveto` only move the pen.
const MOVES: [u8; 3] = [4, 21, 22];
/// With this many numbers, `endchar` composes an accented letter.
const ACCENT_NUMBERS: usize = 4;
/// A char string that only sets a width and moves the pen is shorter than this.
const MAX_BLANK_CHAR_STRING: usize = 32;

/// `head`, `loca` and `glyf` are the font's tables of these names.
pub fn is_blank_truetype(head: &[u8], loca: &[u8], glyf: &[u8], glyph: u16) -> Option<bool> {
    let index = usize::from(glyph);
    let is_long = i16::from_be_bytes(bytes(head, 50)?) == LONG_OFFSETS;
    let offset = |index: usize| -> Option<usize> {
        Some(if is_long { u32::from_be_bytes(bytes(loca, index * 4)?) as usize } else { usize::from(u16::from_be_bytes(bytes(loca, index * 2)?)) * 2 })
    };
    let (start, end) = (offset(index)?, offset(index + 1)?);
    if end <= start {
        return Some(true);
    }
    Some(i16::from_be_bytes(bytes(glyf, start)?) == 0)
}

/// `cff` is the whole CFF table.
pub fn is_blank_cff(cff: &[u8], glyph: u16) -> Option<bool> {
    let names = Index::at(cff, usize::from(*cff.get(2)?))?;
    let fonts = Index::at(cff, names.end()?)?;
    let char_strings = Index::at(cff, char_strings_offset(fonts.entry(0)?)?)?;
    Some(draws_nothing(char_strings.entry(usize::from(glyph))?))
}

fn draws_nothing(char_string: &[u8]) -> bool {
    if char_string.len() > MAX_BLANK_CHAR_STRING {
        return false;
    }
    let mut numbers = 0;
    let mut at = 0;
    while let Some(byte) = char_string.get(at) {
        at += match byte {
            28 => 3,
            32..=246 => 1,
            247..=254 => 2,
            255 => 5,
            byte if MOVES.contains(byte) => {
                numbers = 0;
                at += 1;
                continue;
            }
            byte => return *byte == END_CHAR && numbers < ACCENT_NUMBERS,
        };
        numbers += 1;
    }
    false
}

fn char_strings_offset(dictionary: &[u8]) -> Option<usize> {
    let mut at = 0;
    let mut last = 0_i32;
    while let Some(&byte) = dictionary.get(at) {
        at += 1;
        match byte {
            CHAR_STRINGS => return usize::try_from(last).ok(),
            ESCAPE => at += 1,
            0..=21 => {}
            28 => {
                last = i16::from_be_bytes(bytes(dictionary, at)?).into();
                at += 2;
            }
            29 => {
                last = i32::from_be_bytes(bytes(dictionary, at)?);
                at += 4;
            }
            REAL_NUMBER => at += 1 + dictionary.get(at..)?.iter().position(|pair| pair & 0x0F == 0x0F || pair >> 4 == 0x0F)?,
            32..=246 => last = i32::from(byte) - 139,
            247..=250 => {
                last = (i32::from(byte) - 247) * 256 + i32::from(*dictionary.get(at)?) + 108;
                at += 1;
            }
            251..=254 => {
                last = -(i32::from(byte) - 251) * 256 - i32::from(*dictionary.get(at)?) - 108;
                at += 1;
            }
            _ => return None,
        }
    }
    None
}

/// A list of byte strings as CFF stores it.
struct Index<'a> {
    /// Where the list starts in the table; `data` starts there too.
    start: usize,
    data: &'a [u8],
    count: usize,
    offset_size: usize,
}

impl<'a> Index<'a> {
    fn at(cff: &'a [u8], start: usize) -> Option<Self> {
        let data = cff.get(start..)?;
        let count = usize::from(u16::from_be_bytes(bytes(data, 0)?));
        let offset_size = if count == 0 { 0 } else { usize::from(*data.get(2)?) };
        (count == 0 || (1..=4).contains(&offset_size)).then_some(Self { start, data, count, offset_size })
    }

    /// Where entry `index` starts; the one past the last is the end.
    fn offset(&self, index: usize) -> Option<usize> {
        let start = 3 + index * self.offset_size;
        let relative = self.data.get(start..start + self.offset_size)?.iter().fold(0_usize, |value, byte| value << 8 | usize::from(*byte));
        (3 + (self.count + 1) * self.offset_size).checked_add(relative)?.checked_sub(1)
    }

    fn entry(&self, index: usize) -> Option<&'a [u8]> {
        (index < self.count).then(|| self.data.get(self.offset(index)?..self.offset(index + 1)?)).flatten()
    }

    /// Where what follows starts, in the whole table.
    fn end(&self) -> Option<usize> {
        let length = if self.count == 0 { 2 } else { self.offset(self.count)? };
        self.start.checked_add(length)
    }
}

fn bytes<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..at.checked_add(N)?)?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_truetype_glyph_without_contours_is_blank() {
        let mut head = vec![0; 54];
        head[51] = 1;
        let loca: Vec<u8> = [0_u32, 0, 10, 20, 30].iter().flat_map(|offset| offset.to_be_bytes()).collect();
        // No contours, two contours, and one made of other glyphs.
        let glyf: Vec<u8> = [0_i16, 2, -1].iter().flat_map(|contours| [contours.to_be_bytes().to_vec(), vec![0; 8]].concat()).collect();
        let blank: Vec<_> = (0..5).map(|glyph| is_blank_truetype(&head, &loca, &glyf, glyph)).collect();
        assert_eq!(blank, [Some(true), Some(true), Some(false), Some(false), None]);
    }

    #[test]
    fn a_char_string_that_draws_or_calls_is_not_blank() {
        assert!(draws_nothing(&[139, END_CHAR]));
        assert!(draws_nothing(&[139, 139, 22, END_CHAR]));
        assert!(!draws_nothing(&[139, 10, END_CHAR]), "calls a subroutine");
        assert!(!draws_nothing(&[139, 139, 5, END_CHAR]), "draws a line");
        assert!(!draws_nothing(&[139, 139, 139, 139, END_CHAR]), "composes two letters");
        assert!(!draws_nothing(&[]));
    }

    #[test]
    fn the_char_strings_of_a_cff_table_are_found() {
        let index = |entries: &[&[u8]]| {
            let mut data = vec![0, entries.len() as u8, 1, 1];
            entries.iter().fold(1, |offset, entry| {
                data.push(offset + entry.len() as u8);
                offset + entry.len() as u8
            });
            [data, entries.concat()].concat()
        };
        let names = index(&[b"Lamp"]);
        let offset = (4 + names.len() + index(&[&[0, 0, 0, CHAR_STRINGS]]).len()) as u8;
        let dictionary = index(&[&[28, 0, offset, CHAR_STRINGS]]);
        let cff = [vec![1, 0, 4, 1], names, dictionary, index(&[&[139, END_CHAR], &[139, 139, 5, END_CHAR]])].concat();
        assert_eq!([0, 1, 2].map(|glyph| is_blank_cff(&cff, glyph)), [Some(true), Some(false), None]);
        for length in 0..cff.len() {
            let _ = is_blank_cff(&cff[..length], 1);
        }
    }

    #[test]
    fn tables_of_any_bytes_are_read_without_a_fault() {
        let mut state = 0x9E37_79B9_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for _ in 0..20_000 {
            let table: Vec<u8> = (0..next() % 96).map(|_| if next() % 3 == 0 { (next() % 8) as u8 } else { next() as u8 }).collect();
            let glyph = (next() % 40) as u16;
            let _ = is_blank_cff(&table, glyph);
            let (head, rest) = table.split_at(table.len().min(54));
            let _ = is_blank_truetype(head, rest, rest, glyph);
        }
    }
}
