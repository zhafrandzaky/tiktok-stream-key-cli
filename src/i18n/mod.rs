use crate::config::Language;
use std::collections::HashMap;
use std::sync::OnceLock;

fn table(lang: Language) -> &'static HashMap<String, String> {
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ID: OnceLock<HashMap<String, String>> = OnceLock::new();
    match lang {
        Language::En => EN.get_or_init(|| {
            serde_json::from_str(include_str!("en.json")).expect("en.json must be valid flat JSON")
        }),
        Language::Id => ID.get_or_init(|| {
            serde_json::from_str(include_str!("id.json")).expect("id.json must be valid flat JSON")
        }),
    }
}

pub fn tr<'a>(lang: Language, key: &'a str) -> &'a str {
    table(lang)
        .get(key)
        .map(String::as_str)
        .map(|value| -> &'a str { value })
        .unwrap_or(key)
}

pub fn trf(lang: Language, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = tr(lang, key).to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

pub fn all_keys(lang: Language) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = table(lang).keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Language;

    #[test]
    fn locale_tables_have_identical_nonempty_keys() {
        let en = all_keys(Language::En);
        let id = all_keys(Language::Id);
        assert_eq!(en, id);
        assert!(!en.is_empty());
        for lang in [Language::En, Language::Id] {
            for key in all_keys(lang) {
                assert!(
                    !tr(lang, key).trim().is_empty(),
                    "empty translation for {key} in {lang:?}"
                );
            }
        }
    }

    #[test]
    fn english_and_indonesian_app_name_defined() {
        assert_eq!(tr(Language::En, "app.name"), "TikTok Live Studio CLI");
        assert_eq!(tr(Language::Id, "app.name"), "TikTok Live Studio CLI");
        assert_ne!(
            tr(Language::En, "session.title"),
            tr(Language::Id, "session.title")
        );
    }

    #[test]
    fn trf_replaces_placeholders() {
        assert_eq!(
            trf(Language::En, "setup.title_counter", &[("count", "3")]),
            "3/100"
        );
        assert_eq!(
            trf(
                Language::Id,
                "setup.title_counter",
                &[("count", "7"), ("extra", "x")]
            ),
            "7/100"
        );
    }

    #[test]
    fn missing_key_falls_back_to_key() {
        assert_eq!(tr(Language::En, "no.such.key"), "no.such.key");
    }
}
