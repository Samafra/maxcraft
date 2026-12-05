//! Locale-independent source keys and bundled UTF-8 translation catalogs.
const SPANISH: &str = include_str!("../locales/es.tsv");

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Locale {
    #[default]
    En,
    Es,
}

impl Locale {
    pub const ALL: [Self; 2] = [Self::En, Self::Es];

    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Es => "Español",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
        }
    }

    /// Persist the stable language code, never the translated display name.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|locale| locale.code() == code)
    }

    fn lookup(self, key: &str) -> Option<&'static str> {
        let catalog = match self {
            Self::En => return None,
            Self::Es => SPANISH,
        };
        catalog.lines().find_map(|line| {
            let (id, value) = line.split_once('\t')?;
            (id == key).then_some(value)
        })
    }

    pub fn text(self, key: &str) -> &str {
        self.lookup(key).unwrap_or(key)
    }

    pub fn has_translation(self, key: &str) -> bool {
        self == Self::En || self.lookup(key).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_fallback_and_spanish() {
        assert_eq!(Locale::En.text("File"), "File");
        assert_eq!(Locale::Es.text("File"), "Archivo");
        assert_eq!(Locale::Es.text("unknown"), "unknown");
    }

    #[test]
    fn stable_locale_codes_round_trip_and_reject_unknown_values() {
        for locale in Locale::ALL {
            assert_eq!(Locale::from_code(locale.code()), Some(locale));
        }
        assert_eq!(Locale::from_code(""), None);
        assert_eq!(Locale::from_code("unknown"), None);
    }

    #[test]
    fn catalog_has_unique_nonempty_keys_and_values() {
        let mut keys = std::collections::HashSet::new();
        for line in SPANISH.lines() {
            let (key, value) = line.split_once('\t').expect("catalog record");
            assert!(!key.is_empty() && !value.is_empty());
            assert!(keys.insert(key), "duplicate key: {key}");
        }
    }
}
