//! Editor translations; Russian source keys and English fallback.
use bevy_egui::egui as e;
#[cfg(test)]
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::sync::RwLock;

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
#[cfg(test)]
thread_local! {
    static CURRENT: Cell<&'static str> = const { Cell::new("ru") };
}
#[cfg(not(test))]
static CURRENT: RwLock<&'static str> = RwLock::new("en");

fn current() -> &'static str {
    #[cfg(test)]
    {
        CURRENT.get()
    }
    #[cfg(not(test))]
    {
        *CURRENT.read().unwrap()
    }
}
fn set_current(language: &'static str) {
    #[cfg(test)]
    CURRENT.set(language);
    #[cfg(not(test))]
    {
        *CURRENT.write().unwrap() = language;
    }
}
#[cfg(test)]
pub fn preview_language(language: &'static str) {
    set_current(language);
}

pub fn settings_path() -> Option<PathBuf> {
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
    let locale = match code.as_str() {
        "zh_CN" | "zh_SG" => "zh_Hans",
        "zh_TW" | "zh_MO" => "zh_Hant",
        "zh_HK" => "yue_Hant",
        _ => known(&code).or_else(|| known(base)).unwrap_or("en"),
    };
    set_current(locale);
}

pub fn tr(key: &str) -> &str {
    let language = current();
    if language == "ru" {
        return key;
    }
    let english = ENGLISH.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/en.json")).expect("English catalog")
    });
    let catalogs = CATALOGS.get_or_init(|| {
        let data = [
            ("ar", include_str!("../locales/ar.json")),
            ("bg", include_str!("../locales/bg.json")),
            ("bn", include_str!("../locales/bn.json")),
            ("ca", include_str!("../locales/ca.json")),
            ("cs", include_str!("../locales/cs.json")),
            ("de", include_str!("../locales/de.json")),
            ("el", include_str!("../locales/el.json")),
            ("eo", include_str!("../locales/eo.json")),
            ("es", include_str!("../locales/es.json")),
            ("es_AR", include_str!("../locales/es_AR.json")),
            ("et", include_str!("../locales/et.json")),
            ("fa", include_str!("../locales/fa.json")),
            ("fi", include_str!("../locales/fi.json")),
            ("fr", include_str!("../locales/fr.json")),
            ("ga", include_str!("../locales/ga.json")),
            ("gl", include_str!("../locales/gl.json")),
            ("he", include_str!("../locales/he.json")),
            ("hu", include_str!("../locales/hu.json")),
            ("id", include_str!("../locales/id.json")),
            ("it", include_str!("../locales/it.json")),
            ("ja", include_str!("../locales/ja.json")),
            ("ka", include_str!("../locales/ka.json")),
            ("km", include_str!("../locales/km.json")),
            ("ko", include_str!("../locales/ko.json")),
            ("lo", include_str!("../locales/lo.json")),
            ("mk", include_str!("../locales/mk.json")),
            ("nb", include_str!("../locales/nb.json")),
            ("nl", include_str!("../locales/nl.json")),
            ("pl", include_str!("../locales/pl.json")),
            ("pt", include_str!("../locales/pt.json")),
            ("pt_BR", include_str!("../locales/pt_BR.json")),
            ("ro", include_str!("../locales/ro.json")),
            ("sk", include_str!("../locales/sk.json")),
            ("sv", include_str!("../locales/sv.json")),
            ("ta", include_str!("../locales/ta.json")),
            ("th", include_str!("../locales/th.json")),
            ("tok", include_str!("../locales/tok.json")),
            ("tr", include_str!("../locales/tr.json")),
            ("uk", include_str!("../locales/uk.json")),
            ("vi", include_str!("../locales/vi.json")),
            ("yue_Hant", include_str!("../locales/yue_Hant.json")),
            ("zh_Hans", include_str!("../locales/zh_Hans.json")),
            ("zh_Hant", include_str!("../locales/zh_Hant.json")),
        ];
        data.into_iter()
            .map(|(code, json)| {
                (
                    code.to_owned(),
                    serde_json::from_str(json).expect("Locale catalog"),
                )
            })
            .collect()
    });
    catalogs
        .get(language)
        .and_then(|catalog| catalog.get(key))
        .or_else(|| english.get(key))
        .map_or(key, String::as_str)
}

pub fn selector(u: &mut e::Ui) {
    let previous = current();
    let mut selected = previous;
    e::ComboBox::from_id_salt("rill_editor_locale")
        .selected_text(previous)
        .width(68.)
        .show_ui(u, |u| {
            for &(code, name) in LANGUAGES {
                u.selectable_value(&mut selected, code, format!("{code} · {name}"));
            }
        });
    if selected != previous {
        set_current(selected);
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
        set_current("en");
        assert_eq!(tr("Сцена"), "Scene");
        assert_eq!(tr("user-model.glb"), "user-model.glb");
        set_current("de");
        assert_eq!(tr("Сцена"), "Szene");
        assert_eq!(tr("Сгенерировать GLB"), "Generate GLB");
        set_current("ru");
        assert_eq!(tr("Сцена"), "Сцена");
    }
}

/// Use installed system fonts as fallbacks. RILL_FONT can supply a custom TTF/OTF.
pub fn ensure_fonts(ctx: &e::Context) {
    let id = e::Id::new("rill_locale_fonts");
    if ctx.data_mut(|d| {
        if d.get_temp::<bool>(id).unwrap_or(false) {
            true
        } else {
            d.insert_temp(id, true);
            false
        }
    }) {
        return;
    }
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("RILL_FONT") {
        paths.push(PathBuf::from(path));
    }
    if let Some(root) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(root).join("Fonts");
        for name in [
            "segoeui.ttf",
            "msyh.ttc",
            "msjh.ttc",
            "meiryo.ttc",
            "malgun.ttf",
            "nirmala.ttf",
            "tahoma.ttf",
        ] {
            paths.push(fonts.join(name));
        }
    }
    for path in [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansKhmer-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansLao-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansGeorgian-Regular.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/PingFang.ttc",
    ] {
        paths.push(PathBuf::from(path));
    }
    let mut fonts = e::FontDefinitions::default();
    for path in [
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
        "/usr/local/share/fonts/Inter-Regular.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            let name = "Inter".to_owned();
            fonts
                .font_data
                .insert(name.clone(), e::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(e::FontFamily::Proportional)
                .or_default()
                .insert(0, name);
            break;
        }
    }
    for (i, path) in paths.iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("rill_system_{i}");
            fonts
                .font_data
                .insert(name.clone(), e::FontData::from_owned(bytes).into());
            for family in [e::FontFamily::Proportional, e::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.clone());
            }
        }
    }
    ctx.set_fonts(fonts);
}
