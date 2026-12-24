//! Where things live: the workspace folder with the user's games, and the private folder an exported
//! game unpacks itself into.
use crate::pack;
use std::fs;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};

static BUILTIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/builtin.pack"));

fn env_dir(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn user_home() -> PathBuf {
    env_dir(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(std::env::temp_dir)
}

/// Per-user application data.
pub fn data_dir() -> PathBuf {
    if let Some(d) = env_dir("ULTRA_DATA") { return d; }
    if cfg!(windows) { env_dir("LOCALAPPDATA").unwrap_or_else(|| user_home().join("AppData/Local")) }
    else if cfg!(target_os = "macos") { user_home().join("Library/Application Support") }
    else { env_dir("XDG_DATA_HOME").unwrap_or_else(|| user_home().join(".local/share")) }
}

/// The folder to work in: the nearest one above here with `games/`, else the user's workspace.
pub fn find_root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    here.ancestors().find(|d| d.join("games").is_dir() && d.join("library").is_dir()).map(Into::into).unwrap_or_else(default_workspace)
}

pub fn default_workspace() -> PathBuf {
    env_dir("ULTRA_HOME").unwrap_or_else(|| user_home().join("Ultra Maker"))
}

fn sum(b: &[u8]) -> String {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b);
    format!("{:016x}", h.finish())
}

/// Creates or updates a workspace. Files that came with the program are refreshed when it is newer,
/// except those the user has changed; games are only ever added on the first run.
pub fn prepare(root: &Path) -> Result<(), String> {
    if BUILTIN.is_empty() || root.join("Cargo.toml").is_file() { return Ok(()); }
    let io = |e: std::io::Error| format!("could not set up {}: {e}", root.display());
    let state = root.join(".ultra/installed.json");
    let old: serde_json::Map<String, serde_json::Value> = fs::read(&state).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let version = sum(BUILTIN);
    connect(root).map_err(io)?;
    if old.get("version").and_then(|v| v.as_str()) == Some(&version) { return Ok(()); }
    let first = old.is_empty();
    let mut new = serde_json::Map::new();
    pack::read(BUILTIN, |name, data| {
        if name.starts_with("games/") && !first { return Ok(()); }
        let f = root.join(name);
        let now = sum(&data);
        let mine = match fs::read(&f) { Err(_) => true, Ok(b) => { let s = sum(&b); s == now || old.get(name).and_then(|v| v.as_str()) == Some(&s) } };
        if mine {
            if let Some(d) = f.parent() { fs::create_dir_all(d)?; }
            fs::write(&f, &data)?;
        }
        if !name.starts_with("games/") { new.insert(name.into(), now.into()); }
        Ok(())
    }).map_err(io)?;
    new.insert("version".into(), version.into());
    fs::create_dir_all(root.join(".ultra")).map_err(io)?;
    fs::write(state, serde_json::to_vec(&new).unwrap()).map_err(io)
}

/// Writes the files that let Claude Code and Codex find the engine from this folder.
fn connect(root: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?.display().to_string();
    let at = root.display().to_string();
    fs::create_dir_all(root.join(".codex"))?;
    let put = |f: PathBuf, s: String| if fs::read_to_string(&f).is_ok_and(|o| o == s) { Ok(()) } else { fs::write(f, s) };
    let mine = |f: &Path| !f.is_file() || fs::read_to_string(f).is_ok_and(|s| s.contains("\"ultra\"") && s.len() < 700 || s.starts_with("# Written by Ultra Maker"));
    let claude = root.join(".mcp.json");
    if mine(&claude) { put(claude, serde_json::to_string_pretty(&serde_json::json!({"mcpServers": {"ultra": {"command": exe, "args": ["mcp", "--root", at]}}})).unwrap())?; }
    let codex = root.join(".codex/config.toml");
    // JSON strings are valid TOML strings.
    if mine(&codex) { put(codex, format!("# Written by Ultra Maker\n[mcp_servers.ultra]\ncommand = {}\nargs = [\"mcp\", \"--root\", {}]\nstartup_timeout_sec = 20\ntool_timeout_sec = 900\n", serde_json::json!(exe), serde_json::json!(at)))?; }
    Ok(())
}

/// Set when this program is an exported game.
pub struct Bundle {
    pub root: PathBuf,
    pub game: String,
    pub saves: PathBuf,
}

/// Unpacks the game this program carries, once per version, into the user's own data folder. Install
/// folders are often read-only, and this way a game stays a single file.
pub fn bundled() -> Result<Option<Bundle>, String> {
    let Ok(exe) = std::env::current_exe() else { return Ok(None) };
    let side = exe.parent().and_then(|d| d.parent()).map(|d| d.join("Resources/game.pack"));
    let found = [Some(exe), side.filter(|_| cfg!(target_os = "macos"))].into_iter().flatten().filter(|f| f.is_file()).find_map(|f| pack::attached(&f).ok().flatten());
    let Some((data, id)) = found else { return Ok(None) };
    let io = |e: std::io::Error| format!("could not unpack the game: {e}");
    // The pack's first file names the game, so later starts need to read no further.
    let mut head = Vec::new();
    let mut all = data;
    let (mut name, mut done) = (String::new(), false);
    let cap = 1 << 16;
    (&mut all).take(cap).read_to_end(&mut head).map_err(io)?;
    let _ = pack::read(&head[..], |n, d| {
        if n == "game" { name = String::from_utf8_lossy(&d).trim().into(); }
        done = true;
        Err(std::io::Error::other("enough"))
    });
    if !done || name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err("this game's data is damaged".into()); }
    let base = data_dir().join("Ultra Games").join(&name);
    let root = base.join(format!("{id:016x}"));
    if !root.join("ready").is_file() {
        let tmp = base.join(format!("{id:016x}.{}", std::process::id()));
        fs::create_dir_all(&tmp).map_err(io)?;
        pack::unpack(head.chain(all), &tmp).map_err(io)?;
        fs::write(tmp.join("ready"), "").map_err(io)?;
        // Another copy may have finished first.
        if fs::rename(&tmp, &root).is_err() { let _ = fs::remove_dir_all(&tmp); }
        if !root.join("ready").is_file() { return Err("could not unpack the game".into()); }
        // Earlier versions of this game: folders named like ours, with our marker in them.
        for d in fs::read_dir(&base).into_iter().flatten().flatten() {
            let n = d.file_name().to_string_lossy().into_owned();
            if d.path() != root && n.len() == 16 && n.chars().all(|c| c.is_ascii_hexdigit()) && d.path().join("ready").is_file() { let _ = fs::remove_dir_all(d.path()); }
        }
    }
    Ok(Some(Bundle { saves: base.join("saves"), root, game: name }))
}

trait Chain { fn chain<R: Read>(&self, r: R) -> std::io::Chain<&[u8], R>; }
impl Chain for Vec<u8> { fn chain<R: Read>(&self, r: R) -> std::io::Chain<&[u8], R> { Read::chain(&self[..], r) } }
