//! Arayüz metinleri. Yeni dil eklemek için bir `Strings` daha yazmak yeterli.

use crate::config::{self, Backend, Language};

pub struct Strings {
    pub chat: &'static str,
    pub new_chat: &'static str,
    pub control: &'static str,
    pub sleep: &'static str,
    pub sleep_here: &'static str,
    pub sleep_corner: &'static str,
    pub next_screen: &'static str,
    pub trick: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub greeting: &'static str,
    pub ask: &'static str,
    pub stop: &'static str,
    pub thinking: &'static str,
    pub copied: &'static str,
    pub offline: &'static str,
    /// `{}` aracın adıdır.
    pub using_tool: &'static str,
    pub answer_ready: &'static str,
    pub problem: &'static str,
    pub cannot_start: &'static str,
    pub no_answer: &'static str,
    pub antigravity_login: &'static str,
    pub config_error: &'static str,
    pub config_applied: &'static str,
    pub placeholder_claude: &'static str,
    pub placeholder_antigravity: &'static str,
    pub unsupported: &'static str,
    pub help: &'static str,
    pub config_template: &'static str,
}

impl Strings {
    pub fn placeholder(&self, backend: Backend) -> &'static str {
        match backend {
            Backend::Claude => self.placeholder_claude,
            Backend::Antigravity => self.placeholder_antigravity,
        }
    }
}

static TR: Strings = Strings {
    chat: "Sohbet",
    new_chat: "Yeni sohbet",
    control: "Klavyeyle kontrol et",
    sleep: "Uyu",
    sleep_here: "Burada uyu",
    sleep_corner: "Sağ alt köşede uyu",
    next_screen: "Diğer ekrana yürü",
    trick: "Numara yap",
    settings: "Ayarlar",
    quit: "Kapat",
    greeting: "Merhaba! Ne soracaksın?",
    ask: "Sor",
    stop: "Durdur",
    thinking: "düşünüyor…",
    copied: "Kopyalandı",
    offline: "İnternet yok. Gelince kendim devam edeceğim…",
    using_tool: "{} kullanıyor…",
    answer_ready: "Yanıt hazır!",
    problem: "Bir sorun çıktı!",
    cannot_start: "Başlatılamadı: {}",
    no_answer: "Yanıt vermeden kapandı.",
    antigravity_login: "Antigravity oturumu kapalı. Terminalde \"agy login\" yazıp giriş yap.",
    config_error: "Ayar dosyasında hata var: {}",
    config_applied: "Ayarlar uygulandı",
    placeholder_claude: "Claude'a sor…",
    placeholder_antigravity: "Antigravity'ye sor…",
    unsupported: "bu masaüstü layer-shell desteklemiyor (niri, Hyprland, Sway veya KDE gerekir)",
    help: include_str!("text/help.tr.txt"),
    config_template: include_str!("text/config.tr.toml"),
};

static EN: Strings = Strings {
    chat: "Chat",
    new_chat: "New chat",
    control: "Control with keyboard",
    sleep: "Sleep",
    sleep_here: "Sleep here",
    sleep_corner: "Sleep in the right corner",
    next_screen: "Walk to the next screen",
    trick: "Do a trick",
    settings: "Settings",
    quit: "Quit",
    greeting: "Hi! What would you like to ask?",
    ask: "Ask",
    stop: "Stop",
    thinking: "thinking…",
    copied: "Copied",
    offline: "No internet. I'll carry on once it's back…",
    using_tool: "using {}…",
    answer_ready: "Answer ready!",
    problem: "Something went wrong!",
    cannot_start: "Could not start: {}",
    no_answer: "It closed without answering.",
    antigravity_login: "Antigravity is signed out. Run \"agy login\" in a terminal.",
    config_error: "There is a mistake in the config file: {}",
    config_applied: "Settings applied",
    placeholder_claude: "Ask Claude…",
    placeholder_antigravity: "Ask Antigravity…",
    unsupported: "this desktop has no layer-shell support (use niri, Hyprland, Sway or KDE)",
    help: include_str!("text/help.en.txt"),
    config_template: include_str!("text/config.en.toml"),
};

pub fn strings(language: Language) -> &'static Strings {
    let turkish = match language {
        Language::Tr => true,
        Language::En => false,
        Language::Auto => gtk4::glib::language_names().first().is_some_and(|l| l.starts_with("tr")),
    };
    if turkish { &TR } else { &EN }
}

/// Seçili dilin metinleri.
pub fn t() -> &'static Strings {
    strings(config::get().language)
}
