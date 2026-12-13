//! Editor translations; Russian source keys and English fallback.
use bevy_egui::egui as e;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

type Dictionary = BTreeMap<String, String>;
type Catalogs = BTreeMap<String, Dictionary>;
static ENGLISH: OnceLock<Dictionary> = OnceLock::new();
static CATALOGS: OnceLock<Catalogs> = OnceLock::new();
const LANGUAGES: &[(&str, &str)] = &[
    ("ru", "Русский"),
    ("en", "English"),
    ("ar", "العربية"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("eo", "Esperanto"),
    ("es", "Español"),
    ("es_AR", "Español (Argentina)"),
    ("et", "Eesti"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("ga", "Gaeilge"),
    ("gl", "Galego"),
    ("he", "עברית"),
    ("hu", "Magyar"),
    ("id", "Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ka", "ქართული"),
    ("km", "ខ្មែរ"),
    ("ko", "한국어"),
    ("lo", "ລາວ"),
    ("mk", "Македонски"),
    ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt_BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("sk", "Slovenčina"),
    ("sv", "Svenska"),
    ("ta", "தமிழ்"),
    ("th", "ไทย"),
    ("tok", "toki pona"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("vi", "Tiếng Việt"),
    ("yue_Hant", "粵語"),
    ("zh_Hans", "简体中文"),
    ("zh_Hant", "繁體中文"),
];
thread_local! {
    static CURRENT: Cell<&'static str> = const { Cell::new("ru") };
}

fn settings_path() -> Option<PathBuf> {
    let dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(dir.join("rill").join("language.txt"))
}

fn known(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|(k, _)| *k == code).map(|(k, _)| *k)
}

pub fn init() {
    let saved = settings_path().and_then(|path| std::fs::read_to_string(path).ok());
    let system = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let code = saved.as_deref().map(str::trim).unwrap_or(&system);
    let code = code.split('.').next().unwrap_or(code).replace('-', "_");
    let base = code.split('_').next().unwrap_or(&code);
    let locale = known(&code).or_else(|| known(base)).unwrap_or("en");
    CURRENT.set(locale);
}

pub fn tr(key: &str) -> &str {
    let language = CURRENT.get();
    if language == "ru" {
        return key;
    }
    let english = ENGLISH.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/en.json")).expect("English catalog")
    });
    let catalogs = CATALOGS.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/catalogs.json")).expect("Locale catalogs")
    });
    catalogs
        .get(language)
        .and_then(|catalog| catalog.get(key))
        .or_else(|| english.get(key))
        .map_or(key, String::as_str)
}

pub fn selector(u: &mut e::Ui) {
    let previous = CURRENT.get();
    let mut selected = previous;
    e::ComboBox::from_id_salt("rill_editor_locale")
        .selected_text(previous)
        .width(72.)
        .show_ui(u, |u| {
            for &(code, name) in LANGUAGES {
                u.selectable_value(&mut selected, code, format!("{code} · {name}"));
            }
        });
    if selected != previous {
        CURRENT.set(selected);
        if let Some(path) = settings_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, selected);
        }
        u.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_and_russian() {
        CURRENT.set("en");
        assert_eq!(tr("Сцена"), "Scene");
        assert_eq!(tr("user-model.glb"), "user-model.glb");
        CURRENT.set("ru");
        assert_eq!(tr("Сцена"), "Сцена");
    }
}
