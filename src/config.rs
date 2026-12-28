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

/// Soruyu yanıtlayan araç.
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

#[derive(Clone, PartialEq, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ai {
    pub backend: Backend,
    pub directory: PathBuf,
    pub access: Access,
    pub model: String,
    pub effort: String,
    pub shell: String,
    /// Sohbetler terminaldeki geçmişte kalsın mı?
    pub history: bool,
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

impl Default for Ai {
    fn default() -> Self {
        Ai {
            backend: Backend::default(),
            directory: PathBuf::new(),
            access: Access::default(),
            model: String::new(),
            effort: String::new(),
            shell: String::new(),
            history: true,
            command: String::new(),
            instructions: String::new(),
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

/// Düşünme düzeyleri. Antigravity'deki modellerde `max` yoktur.
pub const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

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
    let model = &c.ai.model;
    if c.ai.backend == Backend::Claude {
        let name = model.trim().to_lowercase();
        let known = name.is_empty()
            || ["claude", "fable", "opus", "sonnet", "haiku"].iter().any(|n| name.contains(n));
        let hint = if name.contains("gemini") {
            format!("{model} → backend = \"antigravity\"")
        } else {
            format!("? {model} (claude sonnet 5.6, claude opus 5.6…)")
        };
        range("model", known, &hint)?;
    }
    // Claude yanlış düzeyi yalnızca uyarıp geçer, o yüzden burada denetlenir.
    let mut levels = LEVELS.to_vec();
    if c.ai.backend == Backend::Antigravity {
        levels.retain(|l| *l != "max");
    }
    let effort = c.ai.effort.as_str();
    range("effort", effort.is_empty() || levels.contains(&effort), &levels.join(", "))?;
    let shell = &c.ai.shell;
    range("shell", shell.is_empty() || find_shell(shell).is_some(), &format!("? {shell}"))?;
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

/// Kabuğu adından (`"fish"`) ya da yolundan bulur.
pub fn find_shell(shell: &str) -> Option<PathBuf> {
    if shell.is_empty() {
        return None;
    }
    glib::find_program_in_path(expand(Path::new(shell)))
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
             [ai]\nbackend = \"antigravity\"\nmodel = \"gemini neon\"\ndirectory = \"/tmp\"\naccess = \"edit\"",
        )
        .unwrap();
        assert_eq!((c.language, c.look.size), (Language::En, 8));
        assert_eq!(c.look.color, rgb(0x00ff00));
        assert_eq!((c.ai.backend, c.ai.access), (Backend::Antigravity, Access::Edit));
        assert_eq!(c.ai.directory, PathBuf::from("/tmp"));
        assert_eq!(c.behavior, Behavior::default());
        assert!(c.ai.history, "yazılmadıysa kaydeder");
        let c = read(
            "[ai]\nbackend = \"antigravity\"\nmodel = \"gemini helium\"\neffort = \"xhigh\"\nshell = \"/bin/sh\"\nhistory = false",
        )
        .unwrap();
        assert_eq!((c.ai.effort.as_str(), c.ai.history), ("xhigh", false));
    }

    #[test]
    fn the_backend_is_chosen_separately() {
        let backend = |ai: &str| read(&format!("[ai]\n{ai}")).unwrap().ai.backend;
        assert_eq!(backend(""), Backend::Claude);
        for model in ["", "claude", "claude sonnet 5.6", "Opus", "haiku"] {
            assert_eq!(backend(&format!("model = \"{model}\"")), Backend::Claude);
        }
        for model in ["", "gemini neon", "claude sonnet 5.5", "opus 5.5"] {
            let ai = format!("backend = \"antigravity\"\nmodel = \"{model}\"");
            assert_eq!(backend(&ai), Backend::Antigravity);
        }
    }

    /// Dosyanın sonundaki örnek, yorum işaretleri silinince geçerli olmalı ve her ayarı içermeli.
    #[test]
    fn the_commented_example_is_complete() {
        for l in [Language::Tr, Language::En] {
            let template = i18n::strings(l).config_template;
            let (_, example) = template.split_once("# ----").unwrap();
            let example: String = example
                .lines()
                .skip(1)
                .filter(|l| l.starts_with("#[") || l.contains(" = "))
                .map(|l| format!("{}\n", l.strip_prefix('#').unwrap()))
                .collect();
            read(&example).unwrap();
            let keys = |text: &str| {
                let mut out = vec![];
                for (name, value) in text.parse::<toml::Table>().unwrap() {
                    match value {
                        toml::Value::Table(t) => out.extend(t.keys().map(|k| format!("{name}.{k}"))),
                        _ => out.push(name),
                    }
                }
                out.sort();
                out
            };
            assert_eq!(keys(&example), keys(template));
        }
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
            ("[ai]\nmodel = \"gpt 6\"", "? gpt 6 (claude sonnet"),
            ("[ai]\nmodel = \"gemini neon\"", "backend = \"antigravity\""),
            ("[ai]\nbackend = \"gemini\"", "2: "),
            ("[ai]\nbackend = \"antigravity\"\neffort = \"max\"", "low, medium, high, xhigh"),
            ("[ai]\ndirectory = \"/yok/boyle\"", "/yok/boyle"),
            ("language = ", "1: "),
            ("[ai]\neffort = \"cok\"", "low, medium, high, xhigh, max"),
            ("[ai]\neffort = \"none\"", "low, medium"),
            ("[ai]\nshell = \"yok-boyle-kabuk\"", "yok-boyle-kabuk"),
            ("[ai]\nhistory = \"evet\"", "2: "),
        ] {
            let e = read(text).unwrap_err();
            assert!(e.contains(hint), "{text}: {e}");
        }
    }
}
