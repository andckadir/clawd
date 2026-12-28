//! Terminaldeki geçmiş: sohbeti `/resume` listesine ekler ya da `history = false` ise siler.
//!
//! Sohbetin sürebilmesi için araçların kaydı gerekir, bu yüzden kaydedilmeyecek sohbetler de
//! bitene kadar diskte durur. Kimlikleri bir dosyaya yazılır: Clawd düzgün kapanamazsa kalanlar
//! bir sonraki açılışta silinir.

use std::ffi::OsStr;
use std::io::{ErrorKind, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use gtk4::{gio, glib};

use crate::ai;
use crate::config::Backend;

fn claude_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map_or_else(|| glib::home_dir().join(".claude"), PathBuf::from)
}

fn agy_dir() -> PathBuf {
    glib::home_dir().join(".gemini/antigravity-cli")
}

fn record() -> PathBuf {
    glib::user_data_dir().join("clawd/unsaved")
}

/// Kimlik dosya yolunda kullanılır: boş ya da `..` gibi bir değer başka şeyleri sildirmesin.
fn is_id(id: &str) -> bool {
    id.len() >= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn projects(claude: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(claude.join("projects")).into_iter().flatten().flatten().map(|d| d.path())
}

/// Sohbeti terminaldeki `/resume` listesine ekler. Claude Code, `claude -p` sohbetlerini
/// kaydeder ama listelemez; buna kayıttaki ilk mesajın `entrypoint` alanına bakarak karar
/// verir. Yalnızca o alan, dosyanın boyu değişmeden düzeltilir. Süreç kapandıktan sonra
/// çağrılmalıdır. `agy` sohbetleri zaten listelenir.
pub fn list(backend: Backend, id: &str) {
    if backend == Backend::Claude
        && let Err(e) = list_claude(&claude_dir(), id)
    {
        eprintln!("clawd: {id}: {e}");
    }
}

fn list_claude(claude: &Path, id: &str) -> Result<()> {
    const FIELD: &[u8] = br#""entrypoint":"#;
    const HIDDEN: &[u8] = br#""sdk-cli""#;
    const LISTED: &[u8] = br#""cli"    "#;
    let name = format!("{id}.jsonl");
    let Some(path) = projects(claude).map(|p| p.join(&name)).find(|p| p.is_file()) else {
        return Ok(());
    };
    let text = std::fs::read(&path)?;
    // Mesajların içindeki tırnaklar kaçışlı yazıldığından bu dizi yalnızca gerçek alanda geçer.
    let Some(at) = text.windows(FIELD.len()).position(|w| w == FIELD) else { return Ok(()) };
    let at = at + FIELD.len();
    if text[at..].starts_with(HIDDEN) {
        let mut file = std::fs::OpenOptions::new().write(true).open(&path)?;
        file.seek(SeekFrom::Start(at as u64))?;
        file.write_all(LISTED)?;
    }
    Ok(())
}

type Entry = (Backend, String);

fn read(record: &Path) -> Vec<Entry> {
    let text = std::fs::read_to_string(record).unwrap_or_default();
    let entry = |line: &str| {
        let (tool, id) = line.split_once(' ')?;
        let backend = match tool {
            "claude" => Backend::Claude,
            "antigravity" => Backend::Antigravity,
            _ => return None,
        };
        is_id(id).then(|| (backend, id.to_owned()))
    };
    text.lines().filter_map(entry).collect()
}

fn write(record: &Path, entries: &[Entry]) -> Result<()> {
    if entries.is_empty() {
        return match std::fs::remove_file(record) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(dir) = record.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let line = |(backend, id): &Entry| match backend {
        Backend::Claude => format!("claude {id}\n"),
        Backend::Antigravity => format!("antigravity {id}\n"),
    };
    std::fs::write(record, entries.iter().map(line).collect::<String>())
}

/// Sohbeti silinecekler arasına yazar.
pub fn mark_unsaved(backend: Backend, id: &str) {
    let mut entries = read(&record());
    if !is_id(id) || entries.iter().any(|e| e.1 == id) {
        return;
    }
    entries.push((backend, id.to_owned()));
    if let Err(e) = write(&record(), &entries) {
        eprintln!("clawd: {}: {e}", record().display());
    }
}

/// Kaydedilmeyecek sohbetleri siler, sürmekte olan (`active`) hariç.
pub fn discard(active: Option<&str>) {
    let (kept, ended): (Vec<_>, Vec<_>) =
        read(&record()).into_iter().partition(|e| active == Some(&e.1));
    if ended.is_empty() {
        return;
    }
    remove(&ended);
    if let Err(e) = write(&record(), &kept) {
        eprintln!("clawd: {}: {e}", record().display());
    }
}

/// Clawd kapanırken. Süreç o an hâlâ yazıyor olabilir; liste durur, açılışta yeniden bakılır.
pub fn discard_on_exit() {
    remove(&read(&record()));
}

fn remove(entries: &[Entry]) {
    for (backend, id) in entries {
        let result = match backend {
            Backend::Claude => remove_all(&claude_paths(&claude_dir(), id)),
            Backend::Antigravity => remove_agy(id),
        };
        if let Err(e) = result {
            eprintln!("clawd: {id}: {e}");
        }
    }
}

/// Claude Code'un bir sohbet için açtığı dosya ve klasörler.
fn claude_paths(claude: &Path, id: &str) -> Vec<PathBuf> {
    if !is_id(id) {
        return vec![];
    }
    projects(claude)
        .flat_map(|p| [p.join(format!("{id}.jsonl")), p.join(id)])
        .chain(["session-env", "file-history", "tasks"].map(|d| claude.join(d).join(id)))
        .filter(|p| p.symlink_metadata().is_ok())
        .collect()
}

fn remove_all(paths: &[PathBuf]) -> Result<()> {
    for p in paths {
        let is_dir = p.symlink_metadata().is_ok_and(|m| m.is_dir());
        match if is_dir { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) } {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Sohbeti `agy` kendisi siler, ama metnin bir kopyasını `brain` klasöründe bırakır.
fn remove_agy(id: &str) -> Result<()> {
    if !is_id(id) {
        return Ok(());
    }
    remove_all(&[agy_dir().join("brain").join(id)])?;
    let program = ai::program_of(Backend::Antigravity);
    let argv = [&program, OsStr::new("conversations"), OsStr::new("clean"), OsStr::new("--yes"), OsStr::new(id)];
    // Beklenmez: Clawd kapansa da işini bitirir.
    gio::Subprocess::newv(
        &argv,
        gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map(drop)
    .map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const ID: &str = "0b8b9f3e-7a51-4c1d-9d1e-2f6c1a7e5b10";
    const OTHER: &str = "ffffffff-7a51-4c1d-9d1e-2f6c1a7e5b10";

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("projects/-home-x")).unwrap();
        dir
    }

    #[test]
    fn only_the_first_message_is_relabelled() {
        let claude = folder("list");
        let file = claude.join(format!("projects/-home-x/{ID}.jsonl"));
        let before = concat!(
            r#"{"type":"queue","content":"\"entrypoint\":\"sdk-cli\""}"#, "\n",
            r#"{"type":"user","entrypoint":"sdk-cli","n":1}"#, "\n",
            r#"{"type":"assistant","entrypoint":"sdk-cli","n":2}"#, "\n",
        );
        std::fs::write(&file, before).unwrap();
        // İkinci çağrı (sohbetin devamı) başka bir şeyi değiştirmez.
        for _ in 0..2 {
            list_claude(&claude, ID).unwrap();
            let after = std::fs::read_to_string(&file).unwrap();
            assert_eq!(after.len(), before.len());
            let lines: Vec<Value> =
                after.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
            assert_eq!(lines[1]["entrypoint"], "cli");
            assert_eq!(lines[2]["entrypoint"], "sdk-cli");
            assert_eq!(after.lines().next(), before.lines().next());
        }
        assert!(list_claude(&claude, OTHER).is_ok());
        std::fs::remove_dir_all(&claude).unwrap();
    }

    #[test]
    fn removes_only_that_chat() {
        let claude = folder("remove");
        let project = claude.join("projects/-home-x");
        for id in [ID, OTHER] {
            std::fs::write(project.join(format!("{id}.jsonl")), "x").unwrap();
            std::fs::create_dir_all(project.join(id).join("tool-results")).unwrap();
            std::fs::create_dir_all(claude.join("session-env").join(id)).unwrap();
        }
        assert_eq!(claude_paths(&claude, ID).len(), 3);
        remove_all(&claude_paths(&claude, ID)).unwrap();
        assert!(claude_paths(&claude, ID).is_empty());
        assert_eq!(claude_paths(&claude, OTHER).len(), 3);
        std::fs::remove_dir_all(&claude).unwrap();
    }

    #[test]
    fn bad_ids_never_reach_the_disk() {
        for id in ["", ".", "..", "../../..", "kisa", &format!("{ID}/.."), &ID.replace('-', "/")] {
            assert!(!is_id(id), "{id}");
            assert!(claude_paths(Path::new("/"), id).is_empty());
        }
    }

    #[test]
    fn record_round_trip() {
        let file = folder("record").join("a/unsaved");
        assert!(read(&file).is_empty());
        let entries =
            vec![(Backend::Claude, ID.to_owned()), (Backend::Antigravity, OTHER.to_owned())];
        write(&file, &entries).unwrap();
        assert_eq!(read(&file), entries);
        std::fs::write(&file, format!("claude ..\nbaska {ID}\nclaude {ID}\n")).unwrap();
        assert_eq!(read(&file), entries[..1]);
        write(&file, &[]).unwrap();
        assert!(!file.exists() && write(&file, &[]).is_ok());
    }
}
