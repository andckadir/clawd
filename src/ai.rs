//! Claude Code'u (`claude`) veya Antigravity'yi (`agy`) başlatır ve akış halindeki JSON
//! çıktısını ortak olaylara çevirir.

use std::ffi::OsString;

use gtk4::gio::prelude::*;
use gtk4::{gio, glib};
use serde_json::{Value, json};

use crate::config::{self, Access, Ai, Backend, LEVELS};
use crate::crab::Work;
use crate::history;
use crate::i18n::t;

const PERSONA: &str = "You are Clawd, a small pixel crab mascot living on the user's desktop, \
and you answer inside a small speech bubble. Be short, warm and direct. The bubble does not \
render Markdown: write plain text without tables, headings, links or code fences. Reply in the \
language the user writes in.";
const READ_ONLY: &str = "You can only read files here. Changing files and running commands is \
blocked, so do not try; if the user asks for that, suggest using the terminal instead.";
const FULL_ACCESS: &str = "You are connected to the user's real computer (Linux desktop): you can \
read and write files anywhere they can and run any command, so do what they ask instead of \
explaining how. Start graphical apps detached so they stay open after you answer, for example \
`setsid -f firefox >/dev/null 2>&1`; `xdg-open` opens files and links. Nobody confirms your \
commands, so if a request would delete, overwrite or send something the user did not clearly ask \
for, ask in your answer first.";
/// Bağlantı iş yarımken koptuysa, internet gelince gönderilir.
pub const CONTINUE: &str = "(The internet connection dropped and is back now. Carry on with my \
last request from where you were; check what is already done instead of doing it twice.)";

#[derive(Debug, PartialEq)]
pub enum Event {
    Session(String),
    /// Yeni bir metin bloğu başladı (araç kullanımından sonra olabilir).
    TextStart,
    Text(String),
    Tool(String),
    ToolDone,
    /// Araç sunucusuna ulaşamıyor olabilir.
    Stalled,
    Done { text: String, is_error: bool },
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// Satır satır gelen çıktıyı çözer.
struct Parser {
    backend: Backend,
    /// Antigravity: ana sohbetin kimliği ve son metnin geldiği adım.
    conversation: String,
    step: Option<i64>,
}

impl Parser {
    fn new(backend: Backend) -> Self {
        Parser { backend, conversation: String::new(), step: None }
    }

    /// JSON olmayan satırlar için `None` döner.
    fn line(&mut self, line: &str) -> Option<Vec<Event>> {
        let v: Value = serde_json::from_str(line).ok().filter(Value::is_object)?;
        Some(match self.backend {
            Backend::Claude => claude_events(&v),
            Backend::Antigravity => self.antigravity_events(&v),
        })
    }

    fn antigravity_events(&mut self, v: &Value) -> Vec<Event> {
        match v["event"].as_str().unwrap_or_default() {
            "init" => {
                self.conversation = text(&v["conversation_id"]);
                vec![Event::Session(self.conversation.clone())]
            }
            "step_update" => {
                let s = &v["step_update"];
                // Alt ajanların iç konuşmaları balona yazılmaz.
                if s["conversation_id"] != self.conversation.as_str() {
                    return vec![];
                }
                match s["step_type"].as_str().unwrap_or_default() {
                    "tool" if s["state"] == "ACTIVE" => vec![Event::Tool(text(&s["tool_name"]))],
                    "tool" => vec![Event::ToolDone],
                    "agent_response" if s["text_delta"].is_string() => {
                        let mut out = vec![];
                        let step = s["step_index"].as_i64();
                        if self.step != step {
                            self.step = step;
                            out.push(Event::TextStart);
                        }
                        out.push(Event::Text(text(&s["text_delta"])));
                        out
                    }
                    _ => vec![],
                }
            }
            "result" => {
                let r = &v["result"];
                let is_error = r["status"] != "SUCCESS";
                let mut error = text(&r["error"]);
                if error.starts_with("authentication failed") {
                    error = t().antigravity_login.to_owned();
                }
                let answer = if is_error && !error.is_empty() { error } else { text(&r["response"]) };
                vec![Event::Done { text: answer.trim().to_owned(), is_error }]
            }
            _ => vec![],
        }
    }
}

fn claude_events(v: &Value) -> Vec<Event> {
    // Alt ajanların iç konuşmaları balona yazılmaz.
    if v["parent_tool_use_id"].is_string() {
        return vec![];
    }
    match v["type"].as_str().unwrap_or_default() {
        "system" if v["subtype"] == "init" => vec![Event::Session(text(&v["session_id"]))],
        // Sunucudan yanıt geldiyse (yoğunluk gibi) durum kodu doludur.
        "system" if v["subtype"] == "api_retry" && v["error_status"].is_null() => {
            vec![Event::Stalled]
        }
        "user" => vec![Event::ToolDone],
        "stream_event" => {
            let e = &v["event"];
            match e["type"].as_str().unwrap_or_default() {
                "content_block_start" => match e["content_block"]["type"].as_str() {
                    Some("text") => vec![Event::TextStart],
                    Some("tool_use" | "server_tool_use") => {
                        vec![Event::Tool(text(&e["content_block"]["name"]))]
                    }
                    _ => vec![],
                },
                "content_block_delta" if e["delta"]["type"] == "text_delta" => {
                    vec![Event::Text(text(&e["delta"]["text"]))]
                }
                _ => vec![],
            }
        }
        "result" => {
            let mut answer = text(&v["result"]);
            if answer.is_empty()
                && let Some(errors) = v["errors"].as_array()
            {
                answer = errors.iter().map(text).collect::<Vec<_>>().join("\n");
            }
            vec![Event::Done { text: answer, is_error: v["is_error"] == true }]
        }
        _ => vec![],
    }
}

/// Aracın yolu. Menüden açılınca PATH'te `~/.local/bin` olmayabilir.
fn program(ai: &Ai) -> OsString {
    if !ai.command.is_empty() {
        return match ai.command.strip_prefix("~/") {
            Some(rest) => glib::home_dir().join(rest).into(),
            None => ai.command.clone().into(),
        };
    }
    find(ai.backend)
}

/// Ayarlar o an başka aracı gösterse bile bu aracın yolu.
pub fn program_of(backend: Backend) -> OsString {
    let ai = &config::get().ai;
    if ai.backend == backend { program(ai) } else { find(backend) }
}

fn find(backend: Backend) -> OsString {
    let name = match backend {
        Backend::Claude => "claude",
        Backend::Antigravity => "agy",
    };
    let local = glib::home_dir().join(".local/bin").join(name);
    glib::find_program_in_path(name)
        .or_else(|| local.exists().then_some(local))
        .map_or_else(|| name.into(), Into::into)
}

/// Sohbet sürerken ayar değişirse eklenir. Yoksa model daha önce söylediğine ("yalnızca
/// okuyabiliyorum") bağlı kalır; `agy` yeni talimatı hiç görmez.
pub fn with_new_settings(ai: &Ai, prompt: &str) -> String {
    format!(
        "{prompt}\n\n<instructions>\nThe user has just changed your settings. Whatever you said \
         earlier about what you can or cannot do here is out of date; this applies now:\n{}\n\
         </instructions>",
        persona(ai)
    )
}

/// Modele verilen talimat: kişiliği, yetkisi ve kabuğu.
pub fn persona(ai: &Ai) -> String {
    let access = match ai.access {
        Access::Read => READ_ONLY,
        Access::Edit => FULL_ACCESS,
    };
    let shell = shell_instruction(ai);
    format!("{PERSONA} {access} {shell}{}", ai.instructions).trim().to_owned()
}

/// Seçilen kabuğun yolu ve adı.
fn shell(ai: &Ai) -> Option<(String, String)> {
    let path = config::find_shell(&ai.shell)?;
    let name = path.file_name()?.to_str()?.to_owned();
    Some((path.to_str()?.to_owned(), name))
}

/// Claude Code komutları yalnızca bash ya da zsh ile çalıştırabilir, `agy` ise hep bash ile.
fn runs_natively(backend: Backend, shell: &str) -> bool {
    shell == "bash" || (shell == "zsh" && backend == Backend::Claude)
}

/// Aracın kendisinin kullanamadığı kabuk (fish gibi) talimatla istenir.
fn shell_instruction(ai: &Ai) -> String {
    match shell(ai) {
        Some((path, name)) if ai.access == Access::Edit && !runs_natively(ai.backend, &name) => {
            format!(
                "Run every command through {name}, the shell the user chose, and write it in \
                 {name} syntax: `SHELL={path} {path} -c '<command>'`. Keep the SHELL= prefix, so \
                 that terminals and apps you open use {name} too. "
            )
        }
        _ => String::new(),
    }
}

/// Model ve düşünme düzeyi seçenekleri.
fn model_args(ai: &Ai) -> Vec<String> {
    let (model, effort) = match ai.backend {
        Backend::Claude => (claude_model(&ai.model), ai.effort.clone()),
        Backend::Antigravity => antigravity_model(&ai.model, &ai.effort),
    };
    let mut args = vec![];
    for (option, value) in [("--model", model), ("--effort", effort)] {
        if !value.is_empty() {
            args.extend([option.to_owned(), value]);
        }
    }
    args
}

/// Claude modellerinin aileleri; "claude" yazılmadan da tanınır.
const FAMILIES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];

/// Claude Code `claude-sonnet-5-6` gibi tam adı kabul eder, "claude sonnet 5.6" gibi yazılanı
/// ona çevirir. Yalnızca "claude" yazıldıysa boş döner, model aracın varsayılanıdır.
/// Tanımadığına dokunmaz, aracın kendi hata iletisi görünür.
fn claude_model(name: &str) -> String {
    let name = name.trim();
    let lower = name.to_lowercase();
    // Uzun bağlam eki: "opus[1m]".
    let (base, suffix) = match lower.strip_suffix("[1m]") {
        Some(base) => (base, "[1m]"),
        None => (lower.as_str(), ""),
    };
    let words: Vec<&str> =
        base.split([' ', '.', '-', '_']).filter(|w| !w.is_empty() && *w != "claude").collect();
    match words.split_first() {
        None => String::new(),
        Some((family, version))
            if FAMILIES.contains(family)
                && version.iter().all(|w| w.bytes().all(|b| b.is_ascii_digit())) =>
        {
            if version.is_empty() {
                // Sürüm yoksa araç en yenisini seçer.
                format!("{family}{suffix}")
            } else {
                format!("claude-{family}-{}{suffix}", version.join("-"))
            }
        }
        _ => name.to_owned(),
    }
}

/// `agy` için model adı ve ayrıca verilecek düzey. Adın sonuna yazılan düzey `effort` ayarından
/// önce gelir. Sürümsüz Gemini adını `agy` yalnızca düzeyi parantez içinde yazılınca tanır:
/// "gemini neon (high)". Sürümlü adda düzey ayrı seçenektir: `gemini-4-neon --effort high`.
fn antigravity_model(name: &str, effort: &str) -> (String, String) {
    let lower = name.to_lowercase();
    let mut words: Vec<&str> =
        lower.split([' ', '.', '-', '_', '(', ')']).filter(|w| !w.is_empty()).collect();
    let mut level = effort;
    if let Some(last) = words.last().filter(|w| LEVELS.contains(w)) {
        level = last;
        words.pop();
    }
    match words[..] {
        ["gemini"] => (String::new(), level.to_owned()),
        ["gemini", family] if !family.bytes().any(|b| b.is_ascii_digit()) => {
            let level = if level.is_empty() { "medium" } else { level };
            (format!("gemini {family} ({level})"), String::new())
        }
        ["gemini", ..] => (words.join("-"), level.to_owned()),
        [first, ..] if first == "claude" || FAMILIES.contains(&first) => {
            if first == "claude" {
                words.remove(0);
            }
            if level.is_empty() {
                return (format!("claude-{}", words.join("-")), String::new());
            }
            // Düzey parantezle verilir: model `agy`'de yoksa hata iletisi var olanları sayar,
            // `--effort` ile ise yalnızca düzeyin desteklenmediğini söyler.
            let version = words.split_off(words.len().min(1)).join(".");
            let words = [&["claude"], &words[..], &[version.as_str()]].concat();
            (format!("{} ({level})", words.join(" ").trim_end()), String::new())
        }
        // Başka modeller olduğu gibi geçer.
        _ => (name.trim().to_owned(), effort.to_owned()),
    }
}

/// Komut satırı ve standart girdiden verilecek metin.
fn command_line(ai: &Ai, session: Option<&str>, prompt: &str) -> (Vec<String>, String) {
    let mut args: Vec<String> = vec![];
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| s.to_string()));
    let stdin = match ai.backend {
        Backend::Claude => {
            let mode = match ai.access {
                Access::Read => "manual",
                // Komutları bir denetleyici inceler, yalnızca tehlikeli görünen reddedilir.
                Access::Edit => "auto",
            };
            add(&["-p", "--output-format", "stream-json", "--verbose"]);
            add(&["--include-partial-messages", "--strict-mcp-config"]);
            // Soracak kimse yok: izin isteyen her şey reddedilir.
            add(&["--permission-prompts", "none", "--permission-mode", mode]);
            add(&["--allowedTools", "WebSearch"]);
            add(&["--append-system-prompt", &persona(ai)]);
            if let Some(id) = session {
                add(&["--resume", id]);
            }
            prompt.to_owned()
        }
        Backend::Antigravity => {
            // `agy` bu kipte sormadan dosya yazıp komut çalıştırır, o yüzden yalnızca okuması
            // istenirse açıkça yasaklanır. Kurallar yalnızca bu süreç içindir, kullanıcının
            // ayarı değişmez.
            let rules = match ai.access {
                Access::Read => json!({
                    "allowNonWorkspaceAccess": false,
                    "permissions": {
                        "deny": ["command(*)", "mcp(*)", "execute_url(*)", "write_file(*)"],
                    },
                }),
                Access::Edit => json!({ "allowNonWorkspaceAccess": true }),
            };
            add(&["--output-format", "stream-json", "--settings", &rules.to_string()]);
            // Sistem talimatı seçeneği yok, ilk mesaja eklenir. Sona yazılır, çünkü `agy`
            // geçmişinde sohbetin adı mesajın başından gelir.
            let message = match session {
                Some(id) => {
                    add(&["--conversation", id]);
                    prompt.to_owned()
                }
                None => format!("{prompt}\n\n<instructions>\n{}\n</instructions>", persona(ai)),
            };
            add(&[&format!("--print={message}")]);
            String::new()
        }
    };
    args.splice(0..0, model_args(ai));
    (args, stdin)
}

/// Araç adına göre yengecin göstereceği iş.
pub fn work(tool: &str) -> Work {
    let tool = tool.to_lowercase();
    let file = ["read", "write", "edit", "file", "glob", "grep", "list_dir"];
    if file.iter().any(|f| tool.contains(f)) { Work::File } else { Work::Computer }
}

/// Süren bir soru.
pub struct Question {
    pub process: gio::Subprocess,
    backend: Backend,
    history: bool,
    stdin: String,
}

pub fn ask(ai: &Ai, session: Option<&str>, prompt: &str) -> Result<Question, glib::Error> {
    let (args, stdin) = command_line(ai, session, prompt);
    let mut argv = vec![program(ai)];
    argv.extend(args.into_iter().map(OsString::from));
    let launcher = gio::SubprocessLauncher::new(
        gio::SubprocessFlags::STDIN_PIPE
            | gio::SubprocessFlags::STDOUT_PIPE
            | gio::SubprocessFlags::STDERR_MERGE,
    );
    launcher.set_cwd(&ai.directory);
    if let Some((path, name)) = shell(ai) {
        // Açılan uygulamalar (terminal gibi) da seçilen kabuğu kullansın.
        launcher.setenv("SHELL", &path, true);
        if ai.backend == Backend::Claude && runs_natively(ai.backend, &name) {
            launcher.setenv("CLAUDE_CODE_SHELL", path, true);
        }
    }
    let argv: Vec<_> = argv.iter().map(OsString::as_os_str).collect();
    let process = launcher.spawn(&argv)?;
    Ok(Question { process, backend: ai.backend, history: ai.history, stdin })
}

impl Question {
    /// Süreç bitene kadar olayları `on_event`'e iletir. Yanıt gelmeden biterse hata döner.
    pub async fn run(self, mut on_event: impl FnMut(Event)) -> Result<(), String> {
        let err = |e: glib::Error| e.message().to_owned();
        let proc = &self.process;
        if let Some(stdin) = proc.stdin_pipe() {
            // Süreç hemen kapanırsa asıl hata çıktıdan okunur, o yüzden yazma hatası yutulur.
            let _ = stdin.write_all_future(self.stdin.into_bytes(), glib::Priority::DEFAULT).await;
            let _ = stdin.close_future(glib::Priority::DEFAULT).await;
        }
        let stdout = proc.stdout_pipe().ok_or_else(|| t().no_answer.to_owned())?;
        let reader = gio::DataInputStream::new(&stdout);
        let mut parser = Parser::new(self.backend);
        let mut done = false;
        let mut session = None;
        let mut noise: Vec<String> = vec![];
        while let Some(line) =
            reader.read_line_utf8_future(glib::Priority::DEFAULT).await.map_err(err)?
        {
            match parser.line(&line) {
                Some(events) => {
                    for e in events {
                        done |= matches!(e, Event::Done { .. });
                        if let Event::Session(id) = &e {
                            session = Some(id.clone());
                        }
                        on_event(e);
                    }
                }
                None if !line.trim().is_empty() => {
                    // `agy` internet yokken de oturum kapalı sanıp giriş bekler.
                    if line.starts_with("Authentication required") {
                        on_event(Event::Stalled);
                    }
                    noise.push(line.to_string());
                }
                None => {}
            }
        }
        proc.wait_future().await.map_err(err)?;
        if let Some(id) = session.filter(|_| self.history) {
            history::list(self.backend, &id);
        }
        if done {
            return Ok(());
        }
        let tail = noise[noise.len().saturating_sub(4)..].join("\n");
        Err(if tail.is_empty() { t().no_answer.into() } else { tail })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(text: &str, is_error: bool) -> Event {
        Event::Done { text: text.into(), is_error }
    }

    #[test]
    fn parses_claude() {
        let mut parser = Parser::new(Backend::Claude);
        let mut p = |s: &str| parser.line(s).unwrap();
        assert_eq!(
            p(r#"{"type":"system","subtype":"init","session_id":"abc"}"#),
            [Event::Session("abc".into())]
        );
        assert_eq!(
            p(r#"{"type":"stream_event","parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"mer"}}}"#),
            [Event::Text("mer".into())]
        );
        assert_eq!(
            p(r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use","name":"Read"}}}"#),
            [Event::Tool("Read".into())]
        );
        assert_eq!(p(r#"{"type":"result","is_error":false,"result":"hi"}"#), [done("hi", false)]);
        assert_eq!(p(r#"{"type":"result","is_error":true,"errors":["yok"]}"#), [done("yok", true)]);
        assert_eq!(
            p(r#"{"type":"stream_event","parent_tool_use_id":"t1","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"x"}}}"#),
            []
        );
        assert_eq!(p(r#"{"type":"rate_limit_event"}"#), []);
        assert_eq!(
            p(r#"{"type":"user","parent_tool_use_id":null,"message":{"content":[{"type":"tool_result"}]}}"#),
            [Event::ToolDone]
        );
        assert_eq!(
            p(r#"{"type":"system","subtype":"api_retry","attempt":1,"error_status":null,"error":"unknown"}"#),
            [Event::Stalled]
        );
        // Sunucu yanıt verdi: internet var.
        assert_eq!(p(r#"{"type":"system","subtype":"api_retry","error_status":529}"#), []);
        assert!(parser.line("Error: bir şey").is_none());
    }

    #[test]
    fn parses_antigravity() {
        let mut parser = Parser::new(Backend::Antigravity);
        let mut p = |s: &str| parser.line(s).unwrap();
        assert_eq!(
            p(r#"{"event":"init","conversation_id":"c1","init":{"tools":[]}}"#),
            [Event::Session("c1".into())]
        );
        assert_eq!(
            p(r#"{"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"read_file"}}"#),
            [Event::Tool("read_file".into())]
        );
        let delta = |step: i32, text: &str| {
            format!(r#"{{"event":"step_update","step_update":{{"conversation_id":"c1","step_index":{step},"state":"ACTIVE","step_type":"agent_response","text_delta":"{text}"}}}}"#)
        };
        assert_eq!(p(&delta(3, "mer")), [Event::TextStart, Event::Text("mer".into())]);
        assert_eq!(p(&delta(3, "haba")), [Event::Text("haba".into())]);
        assert_eq!(p(&delta(5, "!")), [Event::TextStart, Event::Text("!".into())]);
        assert_eq!(p(&delta(6, "x").replace("c1", "alt-ajan")), []);
        assert_eq!(
            p(r#"{"event":"result","result":{"status":"SUCCESS","response":"merhaba\n"}}"#),
            [done("merhaba", false)]
        );
        assert_eq!(
            p(r#"{"event":"result","result":{"status":"ERROR","response":"","error":"kota"}}"#),
            [done("kota", true)]
        );
    }

    #[test]
    fn read_only_unless_asked_otherwise() {
        let ai = |backend, access| Ai { backend, access, ..Default::default() };
        let line = |ai: &Ai| command_line(ai, None, "soru").0.join(" ");
        let claude = line(&ai(Backend::Claude, Access::Read));
        assert!(claude.contains("--permission-mode manual"));
        assert!(claude.contains("--permission-prompts none"));
        assert!(claude.contains("only read files"));
        let claude = line(&ai(Backend::Claude, Access::Edit));
        assert!(claude.contains("--permission-mode auto") && !claude.contains("--disallowedTools"));
        assert!(claude.contains("run any command"));
        let agy = line(&ai(Backend::Antigravity, Access::Read));
        assert!(agy.contains("write_file(*)") && agy.contains("command(*)"));
        let agy = line(&ai(Backend::Antigravity, Access::Edit));
        assert!(!agy.contains("deny") && agy.contains("run any command"));
    }

    #[test]
    fn prompt_and_session_are_passed() {
        let mut ai = Ai { model: "opus".into(), ..Default::default() };
        let (args, stdin) = command_line(&ai, Some("s1"), "-soru");
        assert_eq!(stdin, "-soru");
        assert!(args.join(" ").starts_with("--model opus -p") && args.contains(&"s1".to_owned()));
        (ai.backend, ai.model) = (Backend::Antigravity, String::new());
        let (args, stdin) = command_line(&ai, Some("s1"), "-soru");
        assert_eq!((stdin.as_str(), args.last().unwrap().as_str()), ("", "--print=-soru"));
        let (args, _) = command_line(&ai, None, "-soru");
        let message = args.last().unwrap();
        assert!(message.starts_with("--print=-soru\n") && message.contains("Clawd"));
    }

    #[test]
    fn model_names_are_forgiving() {
        for name in ["sonnet 5.6", "Sonnet 5.6", "sonnet-5.6", "claude-sonnet-5.6", "Claude Sonnet 5.6"] {
            assert_eq!(claude_model(name), "claude-sonnet-5-6", "{name}");
        }
        for (name, id) in [
            ("opus", "opus"),
            ("Claude Opus", "opus"),
            ("opus 5.6 [1m]", "claude-opus-5-6[1m]"),
            ("claude-haiku-5-5", "claude-haiku-5-5"),
            ("claude-haiku-4-5-20251001", "claude-haiku-4-5-20251001"),
            // Modeli araç seçer.
            ("claude", ""),
            ("", ""),
            // Tanınmayanlar değişmez.
            ("claude-sonnet-5-5-low", "claude-sonnet-5-5-low"),
            ("us.anthropic.claude-sonnet-5-6-v1:0", "us.anthropic.claude-sonnet-5-6-v1:0"),
            ("opusplan", "opusplan"),
        ] {
            assert_eq!(claude_model(name), id, "{name}");
        }
    }

    #[test]
    fn antigravity_names_are_forgiving() {
        for (name, effort, model, level) in [
            ("gemini neon", "high", "gemini neon (high)", ""),
            ("Gemini Neon", "", "gemini neon (medium)", ""),
            ("gemini-helium", "low", "gemini helium (low)", ""),
            // Adda yazan düzey önce gelir.
            ("Gemini Neon (Low)", "high", "gemini neon (low)", ""),
            ("gemini neon xhigh", "", "gemini neon (xhigh)", ""),
            ("gemini 4 neon", "", "gemini-4-neon", ""),
            ("gemini-4-neon", "medium", "gemini-4-neon", "medium"),
            ("gemini-4-neon-high", "low", "gemini-4-neon", "high"),
            ("gemini", "", "", ""),
            ("", "", "", ""),
            ("claude sonnet 5.5", "", "claude-sonnet-5-5", ""),
            ("Claude Sonnet 5.5", "high", "claude sonnet 5.5 (high)", ""),
            ("opus-5-5", "medium", "claude opus 5.5 (medium)", ""),
            ("Claude Opus 5.5 (Low)", "high", "claude opus 5.5 (low)", ""),
            ("claude-opus-5-5-high", "", "claude opus 5.5 (high)", ""),
            // Sürümsüz adı `agy` tanımaz; var olanları sayan hatası görünsün.
            ("claude sonnet", "high", "claude sonnet (high)", ""),
            ("Orchestrator (Neon)", "", "Orchestrator (Neon)", ""),
        ] {
            assert_eq!(antigravity_model(name, effort), (model.into(), level.into()), "{name}");
        }
    }

    #[test]
    fn model_and_effort_are_passed() {
        let line = |backend, model: &str, effort: &str| {
            let ai = Ai { backend, model: model.into(), effort: effort.into(), ..Default::default() };
            command_line(&ai, None, "x").0.join(" ")
        };
        assert!(line(Backend::Claude, "claude sonnet 5.6", "high").starts_with("--model claude-sonnet-5-6 --effort high -p"));
        assert!(line(Backend::Antigravity, "gemini 4 neon", "high").starts_with("--model gemini-4-neon --effort high --out"));
        assert!(line(Backend::Antigravity, "gemini neon", "high").starts_with("--model gemini neon (high) --out"));
        assert!(line(Backend::Antigravity, "claude sonnet 5.5", "").starts_with("--model claude-sonnet-5-5 --out"));
        assert!(line(Backend::Claude, "", "").starts_with("-p"));
        assert!(line(Backend::Antigravity, "", "").starts_with("--output-format"));
    }

    #[test]
    fn changed_settings_are_announced() {
        let ai = |access| Ai { access, ..Default::default() };
        assert_ne!(persona(&ai(Access::Read)), persona(&ai(Access::Edit)));
        let message = with_new_settings(&ai(Access::Edit), "yaz");
        assert!(message.starts_with("yaz\n") && message.contains("run any command"));
    }

    #[test]
    fn other_shells_are_asked_for() {
        let ask = |backend, access, shell: &str| {
            shell_instruction(&Ai {
                backend,
                access,
                shell: shell.into(),
                ..Default::default()
            })
        };
        // `sh` her sistemde vardır ve iki araç da onu kendisi kullanmaz.
        for backend in [Backend::Claude, Backend::Antigravity] {
            assert!(ask(backend, Access::Edit, "sh").contains("/sh -c '"));
            assert_eq!(ask(backend, Access::Read, "sh"), "");
            assert_eq!(ask(backend, Access::Edit, "bash"), "");
            assert_eq!(ask(backend, Access::Edit, ""), "");
        }
        assert!(runs_natively(Backend::Claude, "zsh"));
        assert!(!runs_natively(Backend::Antigravity, "zsh"));
    }

    #[test]
    fn tools_map_to_work() {
        for tool in ["Read", "Write", "Edit", "NotebookEdit", "read_file", "write_file"] {
            assert_eq!(work(tool), Work::File, "{tool}");
        }
        for tool in ["Bash", "run_command", "WebSearch"] {
            assert_eq!(work(tool), Work::Computer, "{tool}");
        }
    }
}
