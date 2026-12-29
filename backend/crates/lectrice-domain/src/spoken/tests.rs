use std::collections::HashSet;

use super::*;
use crate::audiobook::is_plain_id;
use crate::backup_settings::BackupCorrections;
use crate::ids::SentenceId;

fn sentence(text: &str, speech_text: Option<&str>) -> Sentence {
    Sentence { id: SentenceId(1), text: text.into(), page_index: 1, speech_text: speech_text.map(str::to_string) }
}

fn all_on() -> Corrections {
    Corrections::chosen(&CorrectionChoices::default())
}

/// With one entry only, so that no other one helps or hides a mistake.
fn only(id: &str) -> Corrections {
    let mut choices = CorrectionChoices::default();
    correction_entries(&choices.clone()).iter().filter(|entry| entry.id != id).for_each(|entry| choices.switch(&entry.id, false));
    Corrections::chosen(&choices)
}

fn said(text: &str, corrections: &Corrections) -> String {
    spoken_form(&sentence(text, None), corrections).text().to_string()
}

fn check(id: &str, changed: &[(&str, &str)], unchanged: &[&str]) {
    let one = only(id);
    for (written, spoken) in changed.iter().copied().chain(unchanged.iter().map(|text| (*text, *text))) {
        assert_eq!(said(written, &one), spoken, "{id}: {written}");
        assert_eq!(said(spoken, &all_on()), said(&said(spoken, &all_on()), &all_on()), "twice: {written}");
        assert_eq!(said(spoken, &one), spoken, "twice: {written}");
        assert_tiles(&sentence(written, None), &all_on());
    }
}

/// Every byte of both texts belongs to exactly one piece, and what is called the same is the same.
fn assert_tiles(sentence: &Sentence, corrections: &Corrections) {
    let form = spoken_form(sentence, corrections);
    let (mut spoken, mut shown) = (0, 0);
    for piece in form.pieces() {
        assert_eq!((piece.spoken.start, piece.shown.start), (spoken, shown), "{sentence:?}");
        assert_eq!(piece.is_as_shown, form.text()[piece.spoken.clone()] == sentence.text[piece.shown.clone()], "{sentence:?}");
        (spoken, shown) = (piece.spoken.end, piece.shown.end);
    }
    assert_eq!((spoken, shown), (form.text().len(), sentence.text.len()));
}

/// The pieces as (spoken, shown).
fn pairs(shown: &str, speech_text: Option<&str>) -> Vec<(String, String)> {
    let sentence = sentence(shown, speech_text);
    let form = spoken_form(&sentence, &all_on());
    assert_tiles(&sentence, &all_on());
    form.pieces().into_iter().map(|piece| (form.text()[piece.spoken].to_string(), shown[piece.shown].to_string())).collect()
}

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(spoken, shown)| (spoken.to_string(), shown.to_string())).collect()
}

#[test]
fn a_title_before_a_name() {
    check(
        "titles",
        &[
            ("Dr. Smith lives here.", "Doctor Smith lives here."),
            ("Today Mr. Brown met Mrs. Green, Ms. White and Prof. Black.", "Today Mister Brown met Mrs Green, Miz White and Professor Black."),
            ("Mr. and Mrs. Brown left.", "Mister and Mrs Brown left."),
            ("Prof. Dr. Klein is in.", "Professor Doctor Klein is in."),
            ("Hello Mr. Reed,", "Hello Mister Reed,"),
            ("(Dr. J. Hill)", "(Doctor J. Hill)"),
        ],
        &[
            "He asked the Dr. about it.",
            "They live at 5 Elm Dr. London is far.",
            "They live at 5 Elm Dr. Then they moved.",
            "We saw the Dr. The door was open.",
            "Drive to Mrsa.",
            "The Dr.",
            "ADr. Smith",
        ],
    );
}

#[test]
fn the_number_of_a_ruler() {
    check(
        "rulers",
        &[
            ("Henry VIII had six wives.", "Henry the Eighth had six wives."),
            ("Henry VIII’s wives and Louis XIV's palace", "Henry the Eighth’s wives and Louis the Fourteenth's palace"),
            ("HENRY VIII", "HENRY the Eighth"),
            ("Henry the VIII was there.", "Henry the Eighth was there."),
            ("Pope John XXIII and John Paul II met.", "Pope John the Twenty-third and John Paul the Second met."),
            ("Queen Elizabeth I was born in Greenwich.", "Queen Elizabeth the First was born in Greenwich."),
            ("King Juan Carlos I and King Charles I.", "King Juan Carlos the First and King Charles the First."),
            ("Henry V won.", "Henry the Fifth won."),
            ("It was Charles X.", "It was Charles the Tenth."),
            // As older books write it.
            ("Louis XVI., King of France, and Charles X., his brother", "Louis the Sixteenth, King of France, and Charles the Tenth, his brother"),
            ("Under Charles I., and under Louis XVI. they were poor.", "Under Charles the First, and under Louis the Sixteenth they were poor."),
        ],
        &[
            "I am Henry.",
            "With Henry I.",
            "With Henry I went home.",
            "Elizabeth I think so.",
            "King Charles I think you are wrong.",
            "George V. Higgins wrote it.",
            "George V Higgins wrote it.",
            "World War I",
            "MIX and match.",
            "Mark II is a tank.",
            "Malcolm X spoke.",
            "Henry MIX",
            "Henry IIII",
            "Mary XXX",
            "James V-shaped",
            "John C is a language.",
            "Rocky II",
        ],
    );
}

#[test]
fn the_number_of_a_chapter() {
    check(
        "chapters",
        &[
            ("Chapter IV begins here.", "Chapter 4 begins here."),
            ("Part I. Beginnings", "Part 1. Beginnings"),
            ("PART I Introduction", "PART 1 Introduction"),
            ("Part I, Beginnings", "Part 1, Beginnings"),
            ("Part I covers it, and Part II shows it.", "Part 1 covers it, and Part 2 shows it."),
            ("See Part I and Part II.", "See Part 1 and Part 2."),
            ("Parts I and II, chapters IV–VI", "Parts 1 and 2, chapters 4–6"),
            ("Volumes II, III and V of it", "Volumes 2, 3 and 5 of it"),
            ("Vol. II (see Book V)", "Vol. 2 (see Book 5)"),
            ("World War I ended, and World War II began.", "World War One ended, and World War Two began."),
            ("World War I", "World War One"),
            ("In World War I, before World War II-era ships", "In World War One, before World War Two-era ships"),
            ("World War I’s causes; WORLD WAR I", "World War One’s causes; WORLD WAR One"),
            ("World Wars I and II", "World Wars One and Two"),
            ("the ‘World War I’ room", "the ‘World War One’ room"),
            ("World War I had many causes, and World War I was long.", "World War One had many causes, and World War One was long."),
            ("Type II errors, section XI", "Type 2 errors, section 11"),
            ("Chapter XX", "Chapter 20"),
            ("Volume I", "Volume 1"),
        ],
        &[
            "I am here.",
            "The World War I fought in was long over.",
            "After the World War I have no home.",
            "After the World War I’m old, and I’ve no home.",
            "In this World War I am a cook.",
            "World War I/II",
            "World War IV",
            "The world war I saw",
            "MIX",
            "Part MIX",
            "The Part I Played",
            "The Book I Read",
            "Books I love",
            "Books I Love",
            "For my Part I think so.",
            "In the first Part I said so.",
            "Part I and my friend wrote.",
            "in this chapter I show it",
            "Type I errors",
            "Section V",
            "Section C",
            "Part C and Part D",
            "Type XX",
            "Figure II-1",
            "Part II-B and Part V/2",
            "Chapter IIII",
            "Partly II",
        ],
    );
}

#[test]
fn money_is_said_after_its_number() {
    check(
        "money",
        &[
            ("It cost $3.5 million.", "It cost 3.5 million dollars."),
            ("A $20 million deal, a $3.5 billion one", "A 20 million dollar deal, a 3.5 billion dollar one"),
            ("less than $10M USD a year", "less than 10 million US dollars a year"),
            ("$50k, £3m and €2bn", "50 thousand dollars, 3 million pounds and 2 billion euros"),
            ("$1,234.56 (or more)", "1,234 dollars and 56 cents (or more)"),
            ("$1,234.56.", "1,234 dollars and 56 cents."),
            ("$0.25, $1.75 and $5.00", "25 cents, 1 dollar and 75 cents and 5 dollars"),
            ("$0.0195 per hour", "0.0195 dollars per hour"),
            ("£19.99 or £0.01", "19 pounds and 99 pence or 1 penny"),
            ("a $19.99 book and a $100 bill", "a 19.99 dollar book and a 100 dollar bill"),
            ("It costs $5, or $7 a month, or $9/month.", "It costs 5 dollars, or 7 dollars a month, or 9 dollars/month."),
            ("$10–$20", "10 dollars–20 dollars"),
            ("He paid £10.", "He paid 10 pounds."),
            ("a $1 coin, only $1", "a 1 dollar coin, only 1 dollar"),
        ],
        &[
            "The first word is $1, the second $2.",
            "print $1",
            "`$10`",
            "\\$10",
            "US$5 million",
            "-$50",
            "$5–10 million",
            "$5-10",
            "$3.5-million deal",
            "$100kg",
            "$10x",
            "$PATH and $HOME",
            "$1.2.3",
            "${10}",
            "$$20",
            "12 € and 5 $",
        ],
    );
}

#[test]
fn st_is_saint_or_street() {
    check(
        "saints-and-streets",
        &[
            ("Baker St. in London", "Baker Street in London"),
            ("He lives on Baker St.", "He lives on Baker Street."),
            ("(on Baker St.)", "(on Baker Street.)"),
            ("Baker St., London, and 42nd St.; both", "Baker Street, London, and 42nd Street; both"),
            ("St. Paul’s Cathedral, St. Albans", "Saint Paul’s Cathedral, Saint Albans"),
            // Never a street.
            ("St. Louis is a city.", "Saint Louis is a city."),
            ("In St. Louis, near Mount St. Helens", "In Saint Louis, near Mount Saint Helens"),
            ("the St. Petersburg line", "the Saint Petersburg line"),
            ("St. Botolph’s, the church of St. Honore", "Saint Botolph’s, the church of Saint Honore"),
        ],
        &[
            "Baker St. The door opened.",
            "221B Baker St. London",
            "221B Baker St. Nowhere else.",
            "Mr. Elmer St.— Oh, come!",
            "The St. is short.",
            "in the St. of dreams",
            "St Paul",
            "1st. Then the 2nd.",
            "St.",
            "Louis St",
        ],
    );
}

#[test]
fn a_short_form_before_a_number() {
    check(
        "before-numbers",
        &[
            ("See No. 5 for more.", "See Number 5 for more."),
            ("the No. 2 bus, nos. 3 and 4", "the Number 2 bus, numbers 3 and 4"),
            ("Fig. 3 shows it, Figs. 4 and 5 don't.", "Figure 3 shows it, Figures 4 and 5 don't."),
            ("fig. 3.2 (p. 7, pp. 9–11)", "figure 3.2 (page 7, pages 9–11)"),
            ("Vol. 3, p.23", "Volume 3, page 23"),
        ],
        &[
            "No. That's wrong.",
            "No. 42 is the answer.",
            "No, 5 of them.",
            "No. of rooms: 5",
            "He said no. Five of them left.",
            "Fig. A",
            "Eat a fig. It is good.",
            "config.p.1",
            "5 p.m. and 6 p.m.",
            "Casino. 5 rooms",
            "Mr. P. Hill",
        ],
    );
}

#[test]
fn less_than_and_greater_than() {
    check(
        "comparisons",
        &[
            ("if n < 10", "if n less than 10"),
            ("If a < b then stop, if x > y go on.", "If a less than b then stop, if x greater than y go on."),
            ("using < 10% (a / b) sand", "using less than 10% (a / b) sand"),
            ("It takes <5 ms, or >90% of the time.", "It takes less than 5 ms, or more than 90% of the time."),
            ("It keeps > 90 % of it for >5 days.", "It keeps more than 90 % of it for more than 5 days."),
            ("(Gulls > 0)", "(Gulls greater than 0)"),
            ("5 > 3 and 0 < x < 1,000", "5 greater than 3 and 0 less than x less than 1,000"),
            ("< 5 ms", "less than 5 ms"),
            ("a < b < c and (a < b)", "a less than b less than c and (a less than b)"),
        ],
        &[
            "File > Save As",
            "Settings > 2 Columns",
            "from 2 > 5 boats",
            "from 5 > 2",
            "2 > 5",
            "> 5 items",
            "a -> b, a => 5, a <- 5",
            "1 << 4, 5 >> 1",
            "n <= 10, n >= 10",
            "Vec<3>, <1>, <b>bold</b>",
            "List<String>",
            "A line with > is a quote.",
            "A > B > C",
            "tide > pier",
            "x > 3D",
            "a <b c> d",
        ],
    );
}

#[test]
fn plain_words() {
    check("versus", &[("Cats vs. dogs, A vs B", "Cats versus dogs, A versus B")], &["revs. up", "TVs. off", "vsync", "VS Code", "vs_code"]);
    check("approximately", &[("It has approx. 5 rooms.", "It has approximately 5 rooms.")], &["Approx", "approx", "approximate"]);
}

#[test]
fn every_example_of_the_list_is_true() {
    let entries = correction_entries(&CorrectionChoices::default());
    for entry in &entries {
        assert!((1..=2).contains(&entry.examples.len()) && entry.on && is_plain_id(&entry.id), "{}", entry.id);
        assert!(!entry.name.is_empty() && entry.explanation.ends_with('.'), "{}", entry.id);
        for example in &entry.examples {
            assert_eq!(said(&example.written, &only(&entry.id)), example.spoken, "{}", entry.id);
            assert_eq!(said(&example.written, &all_on()), example.spoken, "{}", entry.id);
        }
    }
    let ids: HashSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids.len(), entries.len());
}

/// Saved choices, backups and unfinished audiobooks hold them.
#[test]
fn the_ids_stay() {
    let ids: Vec<String> = correction_entries(&CorrectionChoices::default()).into_iter().map(|entry| entry.id).collect();
    let known = ["titles", "rulers", "chapters", "money", "saints-and-streets", "before-numbers", "comparisons", "versus", "approximately"];
    assert!(known.iter().all(|id| ids.iter().any(|other| other == id)), "{ids:?}");
}

#[test]
fn an_entry_that_is_off_changes_nothing() {
    let mut choices = CorrectionChoices::default();
    choices.switch("rulers", false);
    choices.switch("rulers", false);
    let text = "Dr. Hill met Henry VIII.";
    assert_eq!(said(text, &Corrections::chosen(&choices)), "Doctor Hill met Henry VIII.");
    assert_eq!(serde_json::to_string(&choices).unwrap(), r#"{"off":["rulers"]}"#);
    choices.switch("rulers", true);
    assert_eq!(said(text, &Corrections::chosen(&choices)), "Doctor Hill met Henry the Eighth.");
    assert_eq!(choices, CorrectionChoices::default());
    assert_eq!(said(text, &Corrections::default()), text);
}

#[test]
fn ids_of_other_versions_are_kept() {
    let mut choices: CorrectionChoices = serde_json::from_str(r#"{"off":["of-tomorrow"]}"#).unwrap();
    choices.switch("money", false);
    assert_eq!(choices.for_backup().off, ["of-tomorrow", "money"]);
    assert_eq!(correction_entry("of-tomorrow", &choices), None);
    let started: Corrections = serde_json::from_str(r#"{"on":["of-tomorrow","rulers"]}"#).unwrap();
    assert_eq!(said("$20 for Henry VIII", &started), "$20 for Henry the Eighth");
    assert_eq!(serde_json::to_string(&started).unwrap(), r#"{"on":["of-tomorrow","rulers"]}"#);
}

#[test]
fn a_restore_takes_over_the_whole_choice() {
    let mut choices = CorrectionChoices::default();
    choices.switch("money", false);
    choices.restore(&BackupCorrections { off: vec!["rulers".into(), "rulers".into(), "no id".into()] });
    assert_eq!(choices.for_backup().off, ["rulers"]);
}

#[test]
fn two_entries_never_change_the_same_words() {
    assert_eq!(said("Dr. Hill of St. Paul paid $5.7 billion, see No. 5 in Part II vs. Part I.", &all_on()), {
        "Doctor Hill of Saint Paul paid 5.7 billion dollars, see Number 5 in Part 2 versus Part 1."
    });
    assert_eq!(said("Vol. 3, Vol. II", &all_on()), "Volume 3, Vol. 2");
}

#[test]
fn without_corrections_the_words_are_those_of_the_book() {
    for (text, speech_text) in [("Dr. Hill [12] paid $5 million.", Some("Dr. Hill paid $5 million.")), ("Dr. Hill", None), ("https://a.example", Some(""))] {
        let sentence = sentence(text, speech_text);
        let form = spoken_form(&sentence, &Corrections::default());
        assert_eq!((form.text(), form.correction()), (sentence.spoken_text(), None));
        assert_tiles(&sentence, &Corrections::default());
    }
}

#[test]
fn only_changed_words_have_a_name() {
    let sentence = sentence("Henry VIII", None);
    let hash = spoken_form(&sentence, &all_on()).correction().unwrap();
    assert_eq!(spoken_form(&sentence, &only("rulers")).correction(), Some(hash));
    assert_eq!(spoken_form(&sentence, &only("money")).correction(), None);
    // It is in the names of files, so it can't change.
    assert_eq!(hash.to_string(), "8e2a5f1dae1fb45b");
    assert_eq!(SpokenHash::parse(&hash.to_string()), Some(hash));
    for wrong in ["", "12", "00000000000000000", "000000000000000g", "000000000000000A", "+000000000000001"] {
        assert_eq!(SpokenHash::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn every_spoken_word_knows_where_it_stands_in_the_shown_sentence() {
    assert_eq!(pairs("Plain words.", None), owned(&[("Plain words.", "Plain words.")]));
    assert_eq!(pairs("See [12] for more.", Some("See for more.")), owned(&[("See ", "See "), ("", "[12] "), ("for more.", "for more.")]));
    assert_eq!(pairs("Ask Ann[3].", Some("Ask Ann.")), owned(&[("Ask Ann", "Ask Ann"), ("", "[3]"), (".", ".")]));
    assert_eq!(pairs("10 m² big", Some("10 m squared big")), owned(&[("10 m", "10 m"), (" squared", "²"), (" big", " big")]));
    assert_eq!(pairs("https://a.example", Some("")), owned(&[("", "https://a.example")]));
    assert_eq!(pairs("Two  spaces\nhere", Some("Two spaces here")), owned(&[("Two ", "Two "), ("", " "), ("spaces", "spaces"), (" ", "\n"), ("here", "here")]));
    assert_eq!(
        pairs("Henry VIII paid $3.5 million.", None),
        owned(&[("Henry ", "Henry "), ("the Eighth", "VIII"), (" paid ", " paid "), ("3.5 million dollars", "$3.5 million"), (".", ".")])
    );
    // The correction has a part of what the cleaner had joined.
    assert_eq!(
        pairs("Henry[3] VIII ruled", Some("Henry VIII ruled")),
        owned(&[("Henry", "Henry"), ("", "[3]"), (" ", " "), ("the Eighth", "VIII"), (" ruled", " ruled")])
    );
    assert_eq!(pairs("$5[1] million came", Some("$5 million came")), owned(&[("5 million dollars", "$5[1] million"), (" came", " came")]));
    assert_eq!(pairs("", None), []);
}

#[test]
fn a_very_long_sentence_is_mapped_in_time() {
    let shown = "one two [1] three four ".repeat(5_000);
    let spoken = "one two three four ".repeat(5_000);
    let sentence = sentence(&shown, Some(spoken.trim_end()));
    assert_tiles(&sentence, &all_on());
}

/// A PDF can hold anything, and the words are looked at for every sentence that is ready, at every sentence that is played.
#[test]
fn a_hostile_sentence_takes_no_longer_than_its_length() {
    for pattern in ["a < b ", "> 5 < 6 ", "St. ", "$5 million ", "Part II, III ", "Dr. ", "Henry V. ", "No. 5 ", "vs. ", "<", "St.", "I", "World War I'"] {
        let text = pattern.repeat(400_000 / pattern.len());
        let started = std::time::Instant::now();
        said(&text, &all_on());
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "{pattern}: {:?}", started.elapsed());
    }
}

#[test]
fn debug_shows_no_words() {
    let sentence = sentence("Henry VIII", None);
    assert_eq!(format!("{:?}", spoken_form(&sentence, &all_on())), "SpokenForm { sentence_id: SentenceId(1), edits: 1, text_chars: 16 }");
}
