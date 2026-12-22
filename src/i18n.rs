//! Six-language interface (English, Russian, Simplified Chinese, Spanish,
//! French and German) with an English fallback.
//!
//! Translations are embedded at build time, then overridden by files installed
//! by the distribution and by per-user files in the XDG config directory.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const EN_TOML: &str = include_str!("../locales/en.toml");
const RU_TOML: &str = include_str!("../locales/ru.toml");
const ZH_CN_TOML: &str = include_str!("../locales/zh_CN.toml");
const ES_TOML: &str = include_str!("../locales/es.toml");
const FR_TOML: &str = include_str!("../locales/fr.toml");
const DE_TOML: &str = include_str!("../locales/de.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
    ZhCn,
    Es,
    Fr,
    De,
}

impl Lang {
    #[cfg(test)]
    pub const ALL: [Lang; 6] = [Lang::En, Lang::Ru, Lang::ZhCn, Lang::Es, Lang::Fr, Lang::De];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
            Lang::ZhCn => "zh_CN",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
        }
    }

    fn embedded(self) -> &'static str {
        match self {
            Lang::En => EN_TOML,
            Lang::Ru => RU_TOML,
            Lang::ZhCn => ZH_CN_TOML,
            Lang::Es => ES_TOML,
            Lang::Fr => FR_TOML,
            Lang::De => DE_TOML,
        }
    }
}

#[derive(Clone)]
pub struct I18n {
    strings: HashMap<String, String>,
}

impl I18n {
    pub fn load() -> Self {
        Self::load_for(detect_system_lang())
    }

    pub fn load_for(lang: Lang) -> Self {
        let mut strings = parse_toml(EN_TOML);
        if lang != Lang::En {
            strings.extend(parse_toml(lang.embedded()));
        }

        // Distribution files first, then per-user overrides. Later files win,
        // so the XDG config directory is the place to tweak strings without a
        // rebuild. Missing keys keep the bundled English fallback.
        for dir in locale_dirs() {
            if lang != Lang::En {
                strings.extend(read_override(&dir, "en"));
            }
            strings.extend(read_override(&dir, lang.code()));
        }

        Self { strings }
    }

    pub fn t(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn tf(&self, key: &str, args: &[(&str, String)]) -> String {
        let mut text = self.t(key);
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

fn parse_toml(text: &str) -> HashMap<String, String> {
    toml::from_str(text).unwrap_or_else(|error| {
        eprintln!("statusbar: bundled translation is invalid: {error}");
        HashMap::new()
    })
}

fn read_override(dir: &Path, code: &str) -> HashMap<String, String> {
    let file = dir.join(format!("{code}.toml"));
    match fs::read_to_string(&file) {
        Ok(text) => match toml::from_str::<HashMap<String, String>>(&text) {
            Ok(map) => map,
            Err(error) => {
                eprintln!(
                    "statusbar: cannot parse translation {}: {error}",
                    file.display()
                );
                HashMap::new()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(error) => {
            eprintln!(
                "statusbar: cannot read translation {}: {error}",
                file.display()
            );
            HashMap::new()
        }
    }
}

fn locale_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/statusbar/locales"),
        PathBuf::from("/usr/local/share/statusbar/locales"),
    ];
    if let Some(config) = env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        dirs.push(PathBuf::from(config).join("statusbar/locales"));
    } else if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        dirs.push(PathBuf::from(home).join(".config/statusbar/locales"));
    }
    dirs
}

fn detect_system_lang() -> Lang {
    let variables = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];
    let values: Vec<Option<String>> = variables.iter().map(|name| env::var(name).ok()).collect();
    detect_from_values(values.iter().map(|value| value.as_deref()))
}

fn detect_from_values<'a>(values: impl IntoIterator<Item = Option<&'a str>>) -> Lang {
    for value in values.into_iter().flatten() {
        for part in value.split(':') {
            let code = part
                .split(['_', '-', '.', '@'])
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            match code.as_str() {
                "ru" => return Lang::Ru,
                "zh" => return Lang::ZhCn,
                "es" => return Lang::Es,
                "fr" => return Lang::Fr,
                "de" => return Lang::De,
                "en" => return Lang::En,
                _ => {}
            }
        }
    }
    Lang::En
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_have_same_keys() {
        let en = parse_toml(EN_TOML);
        assert!(!en.is_empty());
        for lang in Lang::ALL {
            let translated = parse_toml(lang.embedded());
            for key in en.keys() {
                assert!(
                    translated.contains_key(key),
                    "missing {} translation: {key}",
                    lang.code()
                );
            }
            for key in translated.keys() {
                assert!(
                    en.contains_key(key),
                    "extra {} translation key: {key}",
                    lang.code()
                );
            }
        }
    }

    #[test]
    fn every_language_loads_its_translation() {
        assert_eq!(I18n::load_for(Lang::En).t("memory"), "Memory");
        assert_eq!(I18n::load_for(Lang::Ru).t("memory"), "Память");
        assert_eq!(I18n::load_for(Lang::ZhCn).t("memory"), "内存");
        assert_eq!(I18n::load_for(Lang::Es).t("memory"), "Memoria");
        assert_eq!(I18n::load_for(Lang::Fr).t("memory"), "Mémoire");
        assert_eq!(I18n::load_for(Lang::De).t("memory"), "Arbeitsspeicher");
    }

    #[test]
    fn system_language_detection_handles_locales_and_fallback() {
        assert_eq!(detect_from_values([Some("ru_RU.UTF-8")]), Lang::Ru);
        assert_eq!(detect_from_values([Some("zh_CN.UTF-8")]), Lang::ZhCn);
        assert_eq!(detect_from_values([Some("es_ES.UTF-8")]), Lang::Es);
        assert_eq!(detect_from_values([Some("fr_FR.UTF-8")]), Lang::Fr);
        assert_eq!(detect_from_values([Some("de_DE.UTF-8")]), Lang::De);
        assert_eq!(
            detect_from_values([Some("ru_RU.UTF-8:en_US.UTF-8")]),
            Lang::Ru
        );
        assert_eq!(detect_from_values([Some("pt_BR.UTF-8")]), Lang::En);
        assert_eq!(detect_from_values([Some("C"), None]), Lang::En);
        assert_eq!(detect_from_values([None, Some("de_AT.UTF-8")]), Lang::De);
    }

    #[test]
    fn placeholders_are_replaced() {
        let i18n = I18n::load_for(Lang::Ru);
        let text = i18n.tf(
            "menu_memory",
            &[
                ("percent", "58".to_string()),
                ("used", "9.3 GiB".to_string()),
                ("total", "16.0 GiB".to_string()),
            ],
        );
        assert_eq!(text, "Память: 58% (9.3 GiB / 16.0 GiB)");
    }

    #[test]
    fn unknown_key_falls_back_to_key() {
        assert_eq!(
            I18n::load_for(Lang::En).t("does-not-exist"),
            "does-not-exist"
        );
    }
}
