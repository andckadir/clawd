//! Claude Code'u (`claude`) veya Antigravity'yi (`agy`) başlatır ve akış halindeki JSON
//! çıktısını ortak olaylara çevirir.

use std::ffi::OsString;

use gtk4::gio::prelude::*;
use gtk4::{gio, glib};
use serde_json::{Value, json};

use crate::config::{Access, Ai, Backend};
use crate::i18n::t;

const PERSONA: &str = "You are Clawd, a small pixel crab mascot living on the user's desktop, \
and you answer inside a small speech bubble. Be short, warm and direct. The bubble does not \
render Markdown: write plain text without tables, headings, links or code fences. Reply in the \
language the user writes in.";
const READ_ONLY: &str = "You can only read files here. Changing files and running commands is \
blocked, so do not try; if the user asks for that, suggest using the terminal instead.";
const NO_COMMANDS: &str = "You can read and change files here, but running commands is blocked; \
if the user asks for that, suggest using the terminal instead.";

#[derive(Debug, PartialEq)]
pub enum Event {
    Session(String),
    /// Yeni bir metin bloğu başladı (araç kullanımından sonra olabilir).
    TextStart,
    Text(String),
    Tool(String),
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
    let name = match ai.backend {
        Backend::Claude => "claude",
        Backend::Antigravity => "agy",
    };
    let local = glib::home_dir().join(".local/bin").join(name);
    glib::find_program_in_path(name)
        .or_else(|| local.exists().then_some(local))
        .map_or_else(|| name.into(), Into::into)
}

fn persona(ai: &Ai) -> String {
    let access = match ai.access {
        Access::Read => READ_ONLY,
        Access::Edit => NO_COMMANDS,
    };
    format!("{PERSONA} {access} {}", ai.instructions).trim().to_owned()
}

/// Komut satırı ve standart girdiden verilecek metin.
fn command_line(ai: &Ai, session: Option<&str>, prompt: &str) -> (Vec<String>, String) {
    let mut args: Vec<String> = vec![];
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| s.to_string()));
    let stdin = match ai.backend {
        Backend::Claude => {
            let mode = match ai.access {
                Access::Read => "manual",
                Access::Edit => "acceptEdits",
            };
            add(&["-p", "--output-format", "stream-json", "--verbose"]);
            add(&["--include-partial-messages", "--strict-mcp-config"]);
            // Soracak kimse yok: izin isteyen her şey reddedilir.
            add(&["--permission-prompts", "none", "--permission-mode", mode]);
            add(&["--allowedTools", "WebSearch"]);
            if ai.access == Access::Edit {
                // acceptEdits bazı komutları da (mv, rm…) kendiliğinden onaylar.
                add(&["--disallowedTools", "Bash"]);
            }
            add(&["--append-system-prompt", &persona(ai)]);
            if let Some(id) = session {
                add(&["--resume", id]);
            }
            prompt.to_owned()
        }
        Backend::Antigravity => {
            // `agy` bu kipte sormadan dosya yazıp komut çalıştırır, o yüzden açıkça
            // yasaklanır. Kurallar yalnızca bu süreç içindir, kullanıcının ayarı değişmez.
            let mut deny = vec!["command(*)", "mcp(*)", "execute_url(*)"];
            if ai.access == Access::Read {
                deny.push("write_file(*)");
            }
            let rules = json!({
                "allowNonWorkspaceAccess": false,
                "permissions": { "deny": deny },
            });
            add(&["--output-format", "stream-json", "--settings", &rules.to_string()]);
            // Sistem talimatı seçeneği yok, ilk mesajın başına eklenir.
            let message = match session {
                Some(id) => {
                    add(&["--conversation", id]);
                    prompt.to_owned()
                }
                None => format!("<instructions>\n{}\n</instructions>\n\n{prompt}", persona(ai)),
            };
            add(&[&format!("--print={message}")]);
            String::new()
        }
    };
    if !ai.model.is_empty() {
        args.splice(0..0, ["--model".to_owned(), ai.model.clone()]);
    }
    (args, stdin)
}

/// Süren bir soru.
pub struct Question {
    pub process: gio::Subprocess,
    backend: Backend,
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
    let argv: Vec<_> = argv.iter().map(OsString::as_os_str).collect();
    Ok(Question { process: launcher.spawn(&argv)?, backend: ai.backend, stdin })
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
        let mut noise: Vec<String> = vec![];
        while let Some(line) =
            reader.read_line_utf8_future(glib::Priority::DEFAULT).await.map_err(err)?
        {
            match parser.line(&line) {
                Some(events) => {
                    for e in events {
                        done |= matches!(e, Event::Done { .. });
                        on_event(e);
                    }
                }
                None if !line.trim().is_empty() => noise.push(line.to_string()),
                None => {}
            }
        }
        proc.wait_future().await.map_err(err)?;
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
        assert!(line(&ai(Backend::Claude, Access::Edit)).contains("acceptEdits"));
        let agy = line(&ai(Backend::Antigravity, Access::Read));
        assert!(agy.contains("write_file(*)") && agy.contains("command(*)"));
        let agy = line(&ai(Backend::Antigravity, Access::Edit));
        assert!(!agy.contains("write_file(*)") && agy.contains("command(*)"));
    }

    #[test]
    fn prompt_and_session_are_passed() {
        let mut ai = Ai { model: "m1".into(), ..Default::default() };
        let (args, stdin) = command_line(&ai, Some("s1"), "-soru");
        assert_eq!(stdin, "-soru");
        assert!(args.join(" ").starts_with("--model m1 -p") && args.contains(&"s1".to_owned()));
        ai.backend = Backend::Antigravity;
        let (args, stdin) = command_line(&ai, Some("s1"), "-soru");
        assert_eq!((stdin.as_str(), args.last().unwrap().as_str()), ("", "--print=-soru"));
        let (args, _) = command_line(&ai, None, "-soru");
        assert!(args.last().unwrap().contains("Clawd") && args.last().unwrap().ends_with("-soru"));
    }
}
