//! English and Russian UI. Only new factory labels use the preference.
//! Never translate user-provided text on load or when switching languages.
use std::{collections::BTreeMap, sync::OnceLock};

const ENGLISH: &str = include_str!("../ui/en.json");
pub fn english() -> bool {
    if let Ok(value) = std::env::var("LADA_LANG") {
        match value.as_str() {
            "ru" => return false,
            "en" => return true,
            _ => {}
        }
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn lada_in_english() -> bool;
        }
        // SAFETY: this reads the editor preference and system language in
        // a local autorelease pool. No objects cross the FFI boundary.
        unsafe { lada_in_english() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        !std::env::var("LANG").is_ok_and(|v| v.starts_with("ru"))
    }
}
fn catalog() -> &'static BTreeMap<String, String> {
    static LABELS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    LABELS.get_or_init(|| {
        let mut map: BTreeMap<String, String> =
            serde_json::from_str(ENGLISH).expect("bundled English catalog");
        let messages: BTreeMap<String, String> =
            serde_json::from_str(include_str!("messages.en.json")).expect("bundled messages");
        map.extend(messages);
        map
    })
}
pub fn label(ru: &'static str) -> &'static str {
    text(ru, english())
}
pub fn text(ru: &str, en: bool) -> &str {
    if en {
        catalog().get(ru).map(String::as_str).unwrap_or(ru)
    } else {
        ru
    }
}
/// Localize diagnostics at the UI/CLI boundary only. The project and all
/// successful tool results retain their original free text.
pub fn diagnostic(message: &str) -> String {
    if !message.is_ascii() && english() {
        translate(message, 0)
    } else {
        message.to_owned()
    }
}
fn translate(message: &str, depth: usize) -> String {
    if let Some(line) = catalog().get(message) {
        return line.clone();
    }
    static FORMATS: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    let formats = FORMATS.get_or_init(|| {
        catalog()
            .iter()
            .filter(|(k, _)| k.contains('{'))
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    });
    // Bind only whole messages with matching literal separators. Keep
    // arguments (file names, note IDs, track names) as received.
    for &(source, target) in formats {
        if let Some(out) = render_message(source, target, message, depth) {
            return out;
        }
    }
    message.to_owned()
}
fn render_message(
    mut source: &str,
    mut target: &str,
    mut msg: &str,
    depth: usize,
) -> Option<String> {
    let (prefix, rest) = source.split_once('{')?;
    msg = msg.strip_prefix(prefix)?;
    source = rest;
    let mut out = String::new();
    loop {
        let (key, tail) = source.split_once('}')?;
        let (label, next) = target.split_once('{')?;
        let (en_key, after) = next.split_once('}')?;
        if key != en_key {
            return None;
        }
        out.push_str(label);
        let another = tail.split_once('{');
        let value = if let Some((separator, remainder)) = another {
            let (field, rest) = msg.split_once(separator)?;
            msg = rest;
            source = remainder;
            field
        } else {
            msg.strip_suffix(tail)?
        };
        if depth < 3 && matches!(key, "e" | "why" | "reason") {
            out.push_str(&translate(value, depth + 1));
        } else {
            out.push_str(value);
        }
        if another.is_none() {
            out.push_str(after);
            return Some(out);
        }
        target = after;
    }
}

pub fn script() -> String {
    script_with(ENGLISH)
}

// The standalone guide only needs translations used by the reader.
// Its labels are ordinary uiText literals in the supplied source.
pub(crate) fn reader_script(source: &str) -> String {
    let labels: BTreeMap<_, _> = catalog()
        .iter()
        .filter(|(k, _)| source.contains(k.as_str()))
        .collect();
    script_with(&serde_json::to_string(&labels).expect("reader captions"))
}

fn script_with(values: &str) -> String {
    // Use JSON encoding and escape the HTML end tag for inline scripts.
    let labels = values
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    format!(
        "'use strict';\nwindow.LADA_EN={labels};\n{}",
        include_str!("../ui/language.js")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_arguments_when_localizing_diagnostics() {
        assert_eq!(
            translate("Правка 7. Нет дорожки #12", 0),
            "Edit 7. No track #12"
        );
        assert_eq!(
            translate("Ошибка чтения акустического инструмента «Мелодия»", 0),
            "Cannot read acoustic instrument “Мелодия”"
        );
        assert_eq!(
            translate("unrecognized: Нет дорожки #3", 0),
            "unrecognized: Нет дорожки #3"
        );
        for (src, en) in catalog().iter().filter(|(s, _)| s.contains('{')) {
            assert_eq!(render_message(src, en, src, 0).as_ref(), Some(en), "{src}");
        }
    }
    #[test]
    fn embedded_catalog() {
        let map = catalog();
        for key in [
            "Тёплое течение",
            "Новая партия",
            "Мелодия",
            "Редактор",
            "Слендро",
            "Пелог",
            "Один канал",
            "Инструменты",
            "Сохранить",
        ] {
            assert!(map.contains_key(key), "{key}");
        }
        assert!(
            map.iter()
                .all(|(a, b)| !a.is_empty() && !b.trim().is_empty())
        );
        assert!(!script().contains("</script"));
        assert!(script().contains(r#""Мелодия": "Melody""#));
    }
}
