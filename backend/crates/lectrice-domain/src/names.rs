//! Names of things in the library: those a person gives, and those a PDF brings along.

pub const MAX_BOOK_NAME_CHARS: usize = 200;
const PDF_EXTENSION: &str = ".pdf";

/// What a book is called as long as nobody gives it another name: the title in the PDF, or without one the name of its file. Both come
/// from outside, so they are made fit to show like any other name.
pub fn book_title(pdf_title: Option<&str>, source_file_name: &str) -> String {
    let clean = |raw| clean_name(raw, MAX_BOOK_NAME_CHARS);
    pdf_title.and_then(clean).or_else(|| clean(file_stem(source_file_name))).unwrap_or_default()
}

fn file_stem(file_name: &str) -> &str {
    let stem_length = file_name.len().saturating_sub(PDF_EXTENSION.len());
    match file_name.split_at_checked(stem_length) {
        Some((stem, extension)) if extension.eq_ignore_ascii_case(PDF_EXTENSION) => stem,
        _ => file_name,
    }
}

/// A typed or imported name made fit to show anywhere: one line, no spaces at its ends or in a row, no characters that hide or
/// turn text around, cut to `max_chars`. `None` when nothing is left.
pub fn clean_name(raw: &str, max_chars: usize) -> Option<String> {
    let shown = raw.chars().map(|character| if is_blank(character) { ' ' } else { character });
    let shown: String = shown.filter(|&character| character.is_whitespace() || !is_disguising(character)).collect();
    let on_one_line = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = on_one_line.chars().take(max_chars).collect();
    let name = cut.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

/// Characters that look like a space without being one.
pub(crate) fn is_blank(character: char) -> bool {
    matches!(character, '\u{2800}' | '\u{3164}' | '\u{ffa0}')
}

/// Control characters, direction marks and overrides, and characters without a shape of their own.
pub(crate) fn is_disguising(character: char) -> bool {
    character.is_control()
        || matches!(character,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(raw: &str) -> Option<String> {
        clean_name(raw, 20)
    }

    #[test]
    fn a_name_is_one_line_without_extra_spaces() {
        assert_eq!(clean("  The   Bird\tAtlas\r\n 2 \u{2028}").as_deref(), Some("The Bird Atlas 2"));
        assert_eq!(clean("Café – “Ærø” 🐦").as_deref(), Some("Café – “Ærø” 🐦"));
    }

    #[test]
    fn hidden_and_direction_changing_characters_go() {
        assert_eq!(clean("evil\u{202e}fdp.exe").as_deref(), Some("evilfdp.exe"));
        assert_eq!(clean("a\u{200b}b\u{7}c\u{ad}d\u{61c}e\u{2067}f\u{feff}").as_deref(), Some("abcdef"));
        assert_eq!(clean("\u{2813}\u{2800}\u{3164}\u{2811}").as_deref(), Some("\u{2813} \u{2811}"), "a blank sign is a space");
        for empty in ["", "  \n ", "\u{200b}\u{200d}", "\u{202e} \u{2069}", "\u{e0041}", "\u{3164}", "\u{2800}\u{ffa0}", "\u{34f}\u{1160}\u{fff9}\u{e0100}"] {
            assert_eq!(clean(empty), None, "{empty:?}");
        }
    }

    #[test]
    fn a_long_name_is_cut_at_a_character_and_never_ends_in_a_space() {
        assert_eq!(clean(&"é".repeat(21)).unwrap(), "é".repeat(20));
        assert_eq!(clean("nineteen characters and more").as_deref(), Some("nineteen characters"));
        assert_eq!(clean_name("x", 0), None);
    }

    #[test]
    fn a_book_is_called_as_its_pdf_says_or_else_as_its_file() {
        for (pdf_title, file_name, title) in [
            (Some(" The  Bird\u{202e} Atlas "), "x.pdf", "The Bird Atlas"),
            (Some("\u{200b} "), "Shore Birds.PDF", "Shore Birds"),
            (None, "é.pdf", "é"),
            (None, "notes", "notes"),
            (None, "Ærø", "Ærø"),
            (None, ".pdf", ""),
        ] {
            assert_eq!(book_title(pdf_title, file_name), title);
        }
        let cut = book_title(Some(&"é".repeat(1_000_000)), "x.pdf");
        assert_eq!(cut, "é".repeat(MAX_BOOK_NAME_CHARS));
        assert_eq!(book_title(Some(&cut), "x.pdf"), cut);
    }
}
