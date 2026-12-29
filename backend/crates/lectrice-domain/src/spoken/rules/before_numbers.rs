use std::sync::LazyLock;

use regex::Regex;

use super::super::Edit;
use super::context::char_before;

/// What is written before a number, and what is said.
const SHORT_FORMS: [(&str, &str); 14] = [
    ("No.", "Number"),
    ("no.", "number"),
    ("Nos.", "Numbers"),
    ("nos.", "numbers"),
    ("Fig.", "Figure"),
    ("fig.", "figure"),
    ("Figs.", "Figures"),
    ("figs.", "figures"),
    ("Vol.", "Volume"),
    ("vol.", "volume"),
    ("P.", "Page"),
    ("p.", "page"),
    ("Pp.", "Pages"),
    ("pp.", "pages"),
];

static SHORT_FORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b((?:[Nn]os?|[Ff]igs?|[Vv]ol|[Pp]p?)\.) ?\d").expect("valid regex"));

/// `Fig. 3` is read "Figure 3".
pub(in super::super) fn before_numbers(text: &str) -> Vec<Edit> {
    let short_form = |captures: regex::Captures<'_>| {
        let written = captures.get(1)?;
        let (_, said) = SHORT_FORMS.iter().find(|(short, _)| *short == written.as_str())?;
        // `No. 42 is right.` can be an answer.
        let can_be_answer = written.as_str() == "No." && text[..written.start()].trim_end().is_empty();
        let has_space = text[written.end()..].starts_with(' ');
        // Not the end of `config.p.1`.
        let is_word = char_before(text, written.start()).is_none_or(|before| !before.is_alphanumeric() && !matches!(before, '.' | '-' | '_' | '/' | '\\'));
        (is_word && !can_be_answer).then(|| Edit { range: written.range(), spoken: if has_space { said.to_string() } else { format!("{said} ") } })
    };
    SHORT_FORM.captures_iter(text).filter_map(short_form).collect()
}
