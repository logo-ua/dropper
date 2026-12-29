// Written by dash/words.py from dash/words.
//! What the program says, in every language it knows.
#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    En,
    Uk,
    Ru,
    Ro,
    He,
}

/// Their codes and what they call themselves.
pub const LANGUAGES: [(Language, &str, &str); 5] = [
    (Language::En, "en", "English"),
    (Language::Uk, "uk", "Українська"),
    (Language::Ru, "ru", "Русский"),
    (Language::Ro, "ro", "Română"),
    (Language::He, "he", "עברית"),
];

impl Language {
    pub fn known(code: &str) -> Option<Self> {
        LANGUAGES.iter().find(|l| l.1 == code).map(|l| l.0)
    }

    /// English when the code says nothing.
    pub fn of(code: &str) -> Self {
        Self::known(code).unwrap_or(Self::En)
    }

    pub fn code(self) -> &'static str {
        LANGUAGES[self as usize].1
    }

    pub fn is_rtl(self) -> bool {
        self == Self::He
    }

    /// Which of the forms goes with a number.
    fn form(self, n: u64) -> usize {
        let (one, hundred) = (n % 10, n % 100);
        match self {
            Self::En => (n != 1) as usize,
            Self::Uk | Self::Ru => match (one, hundred) {
                (1, h) if h != 11 => 0,
                (2..=4, h) if !(12..=14).contains(&h) => 1,
                _ => 2,
            },
            Self::Ro => match n {
                1 => 0,
                0 => 1,
                _ if (1..=19).contains(&hundred) => 1,
                _ => 2,
            },
            Self::He => (n.max(1) as usize - 1).min(2),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Words(pub [&'static str; 5]);

impl Words {
    pub fn text(&self, language: Language) -> &'static str {
        self.0[language as usize]
    }

    /// Fills the holes: `[("name", "море.jpg")]`.
    pub fn with(&self, language: Language, holes: &[(&str, &str)]) -> String {
        holes.iter().fold(self.text(language).to_owned(), |s, (hole, value)| s.replace(&format!("{{{hole}}}"), value))
    }

    /// The form that goes with a number, with the number in it.
    pub fn many(&self, language: Language, n: u64) -> String {
        let forms: Vec<&str> = self.text(language).split('~').collect();
        forms[language.form(n).min(forms.len() - 1)].replace("{n}", &n.to_string())
    }
}

pub const EXPIRED: Words = Words(["A new code is needed", "Потрібен новий код", "Нужен новый код", "Este nevoie de un cod nou", "נדרש קוד חדש"]);
pub const EXPIRED_TEXT: Words = Words(["Point the camera at the QR code in the DROPPER window on the computer.", "Наведіть камеру на QR-код у вікні DROPPER на комп’ютері.", "Наведите камеру на QR-код в окне DROPPER на компьютере.", "Îndreaptă camera spre codul QR din fereastra DROPPER de pe computer.", "כוונו את המצלמה אל קוד ה-QR בחלון DROPPER במחשב."]);
