//! The settings in a backup. A newer version may know more fields, and more values for one that is known here; an older one knows fewer. In
//! the fields added since v0.6 a value that can't be understood costs only itself, never the file.

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::audiobook::is_plain_id;
use crate::export::ExportSpeed;
use crate::pauses::PauseStyle;
use crate::spoken::{MAX_IDS, checked_ids};

/// Pixels; each device rounds to a size of its own.
const TEXT_SIZES: std::ops::RangeInclusive<u32> = 8..=100;
const THEMES: [&str; 4] = ["system", "light", "dark", "black"];
/// The first of each list is the usual one. Page and phone say what they stand for (`shared-cases/page-look.json`).
const PAPERS: [&str; 7] = ["system", "light", "cream", "dark", "black", "strong", "strongDark"];
const LETTERS: [&str; 3] = ["usual", "clear", "dyslexic"];
/// Of lines, letters and words.
const SPACINGS: [&str; 3] = ["usual", "wide", "wider"];
const WIDTHS: [&str; 3] = ["usual", "narrow", "wide"];

/// The settings the shells keep. What a device doesn't have, or a backup doesn't say, is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_percent: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_skipped: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_footnotes: Option<bool>,
    /// In pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_size: Option<u32>,
    /// `system`, `light`, `dark` or `black`. All that a version before v0.6 knows of the page: the nearest to its paper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_back: Option<bool>,
    /// Whether the computer stays awake while a book plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stay_awake: Option<bool>,
    /// Whether single letters are keys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_keys: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub pauses: Option<PauseStyle>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub page: Option<BackupPageLook>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub corrections: Option<BackupCorrections>,
}

/// How the page looks. Each field is one of a list of names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupPageLook {
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub paper: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub letters: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub lines: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub spacing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub width: Option<String>,
    /// Whether only the paragraph that is read keeps its full colour.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub quiet: Option<bool>,
    /// Whether the phone's screen stays on while it follows the reading.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_understood")]
    pub screen_on: Option<bool>,
}

/// What the person changed in the list of corrections that comes with the app.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupCorrections {
    /// The ids of the entries that are switched off. Also ids that this version doesn't have: the next device may.
    #[serde(deserialize_with = "or_none")]
    pub off: Vec<String>,
}

impl BackupSettings {
    /// The speed is a step there is, the text size is one that can be read, and the voice and all that is chosen from a list are names.
    /// Whether this device has that voice is for the shell to see.
    pub fn checked(self) -> Self {
        Self {
            voice_id: self.voice_id.filter(|id| is_plain_id(id)),
            speed_percent: self.speed_percent.map(|percent| u32::from(ExportSpeed::nearest(percent).percent())),
            text_size: self.text_size.map(|size| size.clamp(*TEXT_SIZES.start(), *TEXT_SIZES.end())),
            theme: one_of(&THEMES, self.theme),
            page: self.page.map(BackupPageLook::checked).filter(|page| *page != BackupPageLook::default()),
            corrections: self.corrections.map(BackupCorrections::checked),
            ..self
        }
    }
}

impl BackupPageLook {
    fn checked(self) -> Self {
        Self {
            paper: one_of(&PAPERS, self.paper),
            letters: one_of(&LETTERS, self.letters),
            lines: one_of(&SPACINGS, self.lines),
            spacing: one_of(&SPACINGS, self.spacing),
            width: one_of(&WIDTHS, self.width),
            ..self
        }
    }
}

impl BackupCorrections {
    fn checked(self) -> Self {
        Self { off: checked_ids(self.off) }
    }
}

fn one_of(names: &[&str], name: Option<String>) -> Option<String> {
    name.filter(|name| names.contains(&name.as_str()))
}

/// What a value of a field can be made of. Everything else is passed over, without holding it in memory.
trait FromValue<'de>: Sized {
    fn from_bool(_value: bool) -> Option<Self> {
        None
    }

    fn from_text(_text: &str) -> Option<Self> {
        None
    }

    fn from_list<A: SeqAccess<'de>>(mut list: A) -> Result<Option<Self>, A::Error> {
        while list.next_element::<IgnoredAny>()?.is_some() {}
        Ok(None)
    }

    fn from_object<A: MapAccess<'de>>(mut object: A) -> Result<Option<Self>, A::Error> {
        while object.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(None)
    }
}

impl FromValue<'_> for bool {
    fn from_bool(value: bool) -> Option<Self> {
        Some(value)
    }
}

impl FromValue<'_> for String {
    fn from_text(text: &str) -> Option<Self> {
        Some(text.to_string())
    }
}

impl FromValue<'_> for PauseStyle {
    fn from_text(text: &str) -> Option<Self> {
        Self::from_name(text)
    }
}

/// The names in it. Some may come twice, so it reads more than are kept in the end, but not without end.
impl<'de> FromValue<'de> for Vec<String> {
    fn from_list<A: SeqAccess<'de>>(mut list: A) -> Result<Option<Self>, A::Error> {
        let mut names = Vec::new();
        while let Some(IfUnderstood(name)) = list.next_element()? {
            names.extend(name.filter(|_: &String| names.len() < 2 * MAX_IDS));
        }
        Ok(Some(names))
    }
}

impl<'de> FromValue<'de> for BackupPageLook {
    fn from_object<A: MapAccess<'de>>(object: A) -> Result<Option<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(object)).map(Some)
    }
}

impl<'de> FromValue<'de> for BackupCorrections {
    fn from_object<A: MapAccess<'de>>(object: A) -> Result<Option<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(object)).map(Some)
    }
}

/// `None` for a value of another kind than the field has here.
fn if_understood<'de, D: Deserializer<'de>, T: FromValue<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    struct Value<T>(PhantomData<T>);

    impl<'de, T: FromValue<'de>> Visitor<'de> for Value<T> {
        type Value = Option<T>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("any value")
        }

        fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
            Ok(T::from_bool(value))
        }

        fn visit_str<E: Error>(self, text: &str) -> Result<Self::Value, E> {
            Ok(T::from_text(text))
        }

        fn visit_i64<E: Error>(self, _: i64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_u64<E: Error>(self, _: u64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_f64<E: Error>(self, _: f64) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, list: A) -> Result<Self::Value, A::Error> {
            T::from_list(list)
        }

        fn visit_map<A: MapAccess<'de>>(self, object: A) -> Result<Self::Value, A::Error> {
            T::from_object(object)
        }
    }

    deserializer.deserialize_any(Value(PhantomData))
}

fn or_none<'de, D: Deserializer<'de>, T: FromValue<'de> + Default>(deserializer: D) -> Result<T, D::Error> {
    if_understood(deserializer).map(Option::unwrap_or_default)
}

/// [`if_understood`] for the items of a list.
struct IfUnderstood<T>(Option<T>);

impl<'de, T: FromValue<'de>> Deserialize<'de> for IfUnderstood<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if_understood(deserializer).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(file: &str) -> BackupSettings {
        serde_json::from_str::<BackupSettings>(file).unwrap().checked()
    }

    #[test]
    fn settings_are_brought_into_range() {
        let settings = |speed, size, voice: &str, theme: &str| BackupSettings {
            speed_percent: Some(speed),
            text_size: Some(size),
            voice_id: Some(voice.into()),
            theme: Some(theme.into()),
            ..BackupSettings::default()
        };
        assert_eq!(settings(112, 4_000, "af_heart", "black").checked(), settings(110, 100, "af_heart", "black"));
        let checked = settings(u32::MAX, 0, "a voice\n", "<b>").checked();
        assert_eq!((checked.speed_percent, checked.text_size, checked.voice_id, checked.theme), (Some(200), Some(8), None, None));
    }

    #[test]
    fn a_setting_that_a_file_or_an_app_does_not_know_changes_nothing_else() {
        let settings = BackupSettings { step_back: Some(true), stay_awake: Some(false), letter_keys: Some(false), ..BackupSettings::default() };
        let written = serde_json::to_value(&settings).unwrap();
        assert_eq!(written, json!({ "stepBack": true, "stayAwake": false, "letterKeys": false }));
        assert_eq!(serde_json::from_value::<BackupSettings>(written).unwrap().checked(), settings);
        assert_eq!(read(r#"{ "stepBack": true }"#), BackupSettings { step_back: Some(true), ..BackupSettings::default() }, "a file of an older app");
        assert_eq!(read(r#"{ "stepBack": true, "somethingNew": [1] }"#), read(r#"{ "stepBack": true }"#), "a file of a newer one");
    }

    #[test]
    fn the_page_the_pauses_and_the_corrections_come_back_as_they_were_written() {
        let written = json!({
            "theme": "light",
            "pauses": "natural",
            "page": { "paper": "cream", "letters": "clear", "lines": "wide", "spacing": "usual", "width": "narrow", "quiet": false, "screenOn": true },
            "corrections": { "off": ["roman-numerals", "of-a-newer-version"] }
        });
        let settings = read(&written.to_string());
        assert_eq!(serde_json::to_value(&settings).unwrap(), written);
        assert_eq!((settings.pauses, settings.corrections.map(|corrections| corrections.off.len())), (Some(PauseStyle::Natural), Some(2)));
    }

    #[test]
    fn every_name_of_the_lists_is_kept_and_no_other() {
        let lists: [(&str, &[&str]); 5] = [("paper", &PAPERS), ("letters", &LETTERS), ("lines", &SPACINGS), ("spacing", &SPACINGS), ("width", &WIDTHS)];
        for (field, names) in lists {
            for name in names {
                let page = json!({ "page": { field: name } });
                assert_eq!(serde_json::to_value(read(&page.to_string())).unwrap(), page);
            }
            for wrong in ["", "Usual", "sepia", "usual "] {
                assert_eq!(read(&json!({ "stepBack": true, "page": { field: wrong } }).to_string()), read(r#"{ "stepBack": true }"#), "{field} {wrong:?}");
            }
        }
    }

    /// Of the fields added since v0.6. In the older ones another type still spoils the file, as it does for the versions that wrote them.
    #[test]
    fn a_value_of_another_kind_costs_only_itself() {
        for wrong in ["7", "-7", "0.5", "null", "[1, [2]]", "\"huge\"", r#"{ "a": { "b": [1] } }"#] {
            for field in ["pauses", "corrections"] {
                let settings = read(&format!(r#"{{ "{field}": {wrong}, "stepBack": true }}"#));
                assert_eq!((settings.step_back, settings.pauses), (Some(true), None), "{field}: {wrong}");
                assert!(settings.corrections.is_none_or(|corrections| corrections.off.is_empty()), "{field}: {wrong}");
            }
            let settings = read(&format!(r#"{{ "page": {{ "paper": {wrong}, "quiet": {wrong}, "width": "wide" }}, "stepBack": true }}"#));
            assert_eq!(settings.page, Some(BackupPageLook { width: Some("wide".into()), ..BackupPageLook::default() }), "{wrong}");
            assert_eq!(read(&format!(r#"{{ "page": {wrong} }}"#)), BackupSettings::default(), "{wrong}");
            assert_eq!(read(&format!(r#"{{ "corrections": {{ "off": {wrong} }} }}"#)).corrections, Some(BackupCorrections::default()), "{wrong}");
        }
    }

    #[test]
    fn switched_off_corrections_are_names_that_come_once_and_not_without_end() {
        let off = |ids: serde_json::Value| read(&json!({ "corrections": { "off": ids } }).to_string()).corrections.unwrap().off;
        assert_eq!(off(json!(["money", "money", 5, null, "two words", "", ["money"], "streets", "x".repeat(129)])), ["money", "streets"]);
        let many: Vec<String> = (0..5_000).map(|number| format!("entry-{number}")).collect();
        assert_eq!(off(json!(many)), many[..MAX_IDS]);
        assert_eq!(read(r#"{ "corrections": {} }"#).corrections, Some(BackupCorrections::default()), "all are on");
        assert_eq!(read("{}").corrections, None, "the file doesn't say");
    }
}
