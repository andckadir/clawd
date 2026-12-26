//! `~/.config/clawd/config.toml`: okuma, denetleme ve ilk açılışta oluşturma.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::{gdk, glib};
use serde::Deserialize;

use crate::i18n;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Tr,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Claude,
    Antigravity,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    #[default]
    Read,
    Edit,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub language: Language,
    pub look: Look,
    pub behavior: Behavior,
    pub ai: Ai,
}

#[derive(Clone, PartialEq, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    #[serde(deserialize_with = "color")]
    pub color: gdk::RGBA,
    #[serde(deserialize_with = "color")]
    pub eye_color: gdk::RGBA,
    pub size: i32,
}

#[derive(Clone, PartialEq, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Behavior {
    pub wander: bool,
    pub walk_speed: f64,
    pub sleep_after: f64,
    pub move_pointer: bool,
    pub start_screen: String,
}

#[derive(Clone, PartialEq, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ai {
    pub backend: Backend,
    pub directory: PathBuf,
    pub access: Access,
    pub model: String,
    pub command: String,
    pub instructions: String,
}

impl Default for Look {
    fn default() -> Self {
        Look { color: rgb(0xd77757), eye_color: rgb(0x171210), size: 5 }
    }
}

impl Default for Behavior {
    fn default() -> Self {
        Behavior {
            wander: true,
            walk_speed: 70.0,
            sleep_after: 3.0,
            move_pointer: true,
            start_screen: String::new(),
        }
    }
}

fn rgb(hex: u32) -> gdk::RGBA {
    let c = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
    gdk::RGBA::new(c(16), c(8), c(0), 1.0)
}

fn color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<gdk::RGBA, D::Error> {
    let text = String::deserialize(d)?;
    gdk::RGBA::parse(&text)
        .map_err(|_| serde::de::Error::custom(format!("\"{text}\": #rrggbb")))
}

/// Komut satırında verilenler; ayar dosyasından önce gelir.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Overrides {
    pub directory: Option<PathBuf>,
    pub start_screen: Option<String>,
    pub size: Option<i32>,
}

pub fn path() -> PathBuf {
    glib::user_config_dir().join("clawd/config.toml")
}

fn parse(text: &str, over: &Overrides) -> Result<Config, String> {
    let mut c: Config = toml::from_str(text).map_err(|e| {
        let line = e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        let message = e.message().lines().next().unwrap_or_default().to_owned();
        line.map_or(message.clone(), |l| format!("{l}: {message}"))
    })?;
    if let Some(d) = &over.directory {
        c.ai.directory = d.clone();
    }
    if let Some(s) = &over.start_screen {
        c.behavior.start_screen = s.clone();
    }
    if let Some(n) = over.size {
        c.look.size = n;
    }
    let range = |name: &str, ok: bool, limits: &str| {
        if ok { Ok(()) } else { Err(format!("{name}: {limits}")) }
    };
    range("size", (2..=20).contains(&c.look.size), "2-20")?;
    range("walk_speed", (20.0..=400.0).contains(&c.behavior.walk_speed), "20-400")?;
    range("sleep_after", (0.0..=1440.0).contains(&c.behavior.sleep_after), "0-1440")?;
    c.ai.directory = expand(&c.ai.directory);
    range("directory", c.ai.directory.is_dir(), &format!("? {}", c.ai.directory.display()))?;
    Ok(c)
}

/// `~` ve boş yol ev klasörüdür.
fn expand(path: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => glib::home_dir().join(rest),
        Err(_) if path.as_os_str().is_empty() => glib::home_dir(),
        Err(_) => path.to_owned(),
    }
}

/// Dosya hatalıysa hatayı döndürür; ne yapılacağına çağıran karar verir.
pub fn load(over: &Overrides) -> Result<Config, String> {
    match std::fs::read_to_string(path()) {
        Ok(text) => parse(&text, over),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => parse("", over),
        Err(e) => Err(e.to_string()),
    }
}

/// Dosya hatalıyken kullanılan ayarlar.
pub fn fallback(over: &Overrides) -> Config {
    parse("", over).or_else(|_| parse("", &Overrides::default())).unwrap_or_default()
}

/// Dosya yoksa açıklamalı bir örnek yazar. Var olan dosyaya dokunmaz.
pub fn create_if_missing() -> std::io::Result<()> {
    let path = path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::File::create_new(path) {
        Ok(mut f) => f.write_all(i18n::strings(Language::Auto).config_template.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

thread_local! {
    static CURRENT: RefCell<Rc<Config>> = RefCell::default();
}

/// Geçerli ayarlar. Arayüz tek iş parçacığında çalışır.
pub fn get() -> Rc<Config> {
    CURRENT.with_borrow(Rc::clone)
}

pub fn set(config: Config) {
    CURRENT.set(Rc::new(config));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Config, String> {
        parse(text, &Overrides::default())
    }

    #[test]
    fn templates_match_the_defaults() {
        let defaults = read("").unwrap();
        for l in [Language::Tr, Language::En] {
            assert_eq!(read(i18n::strings(l).config_template).unwrap(), defaults);
        }
        assert_eq!(defaults.ai.directory, glib::home_dir());
        assert_eq!(defaults.ai.access, Access::Read);
    }

    #[test]
    fn reads_values() {
        let c = read(
            "language = \"en\"\n[look]\ncolor = \"#00ff00\"\nsize = 8\n\
             [ai]\nbackend = \"antigravity\"\ndirectory = \"/tmp\"\naccess = \"edit\"",
        )
        .unwrap();
        assert_eq!((c.language, c.look.size), (Language::En, 8));
        assert_eq!(c.look.color, rgb(0x00ff00));
        assert_eq!((c.ai.backend, c.ai.access), (Backend::Antigravity, Access::Edit));
        assert_eq!(c.ai.directory, PathBuf::from("/tmp"));
        assert_eq!(c.behavior, Behavior::default());
    }

    #[test]
    fn command_line_wins() {
        let over = Overrides { size: Some(9), directory: Some("/".into()), ..Default::default() };
        let c = parse("[look]\nsize = 4\n[ai]\ndirectory = \"/tmp\"", &over).unwrap();
        assert_eq!((c.look.size, c.ai.directory), (9, PathBuf::from("/")));
    }

    #[test]
    fn reports_mistakes() {
        for (text, hint) in [
            ("[look]\nrenk = 1", "2: "),
            ("[look]\ncolor = \"kırmızımsı\"", "kırmızımsı"),
            ("[look]\nsize = 50", "2-20"),
            ("[ai]\nbackend = \"gpt\"", "gpt"),
            ("[ai]\ndirectory = \"/yok/boyle\"", "/yok/boyle"),
            ("language = ", "1: "),
        ] {
            let e = read(text).unwrap_err();
            assert!(e.contains(hint), "{text}: {e}");
        }
    }
}
