//! Tells the AI programs on this computer about Ultra Maker, so that they can use it from anywhere and
//! not only when started in its folder. Each keeps its list of MCP servers in a file of its own; only
//! our entry in it is added or replaced, and the file as it was is kept beside it.
use crate::home;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "ultra";

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// `{ "mcpServers": { name: { command, args } } }`
    Servers,
    /// The same below `servers`, as VS Code has it.
    Code,
    /// A table in a TOML file, as Codex has it.
    Toml,
}

pub struct Client {
    pub id: &'static str,
    pub name: &'static str,
    /// What to do before it notices.
    pub after: &'static str,
    file: PathBuf,
    /// Exists when the program is installed.
    sign: PathBuf,
    shape: Shape,
}

pub fn clients() -> Vec<Client> {
    clients_in(&home::user_home())
}

fn clients_in(h: &Path) -> Vec<Client> {
    // Where programs keep their settings: %APPDATA%, Application Support or ~/.config.
    let app = if cfg!(windows) { h.join("AppData/Roaming") } else if cfg!(target_os = "macos") { h.join("Library/Application Support") } else { h.join(".config") };
    let c = |id, name, after, file: PathBuf, sign: PathBuf, shape| Client { id, name, after, file, sign, shape };
    vec![
        c("claude", "Claude Code", "Start a new session, or type /mcp to connect", h.join(".claude.json"), h.join(".claude"), Shape::Servers),
        c("claude-desktop", "Claude Desktop", "Quit and reopen Claude", app.join("Claude/claude_desktop_config.json"), app.join("Claude"), Shape::Servers),
        c("codex", "Codex", "Start a new session", h.join(".codex/config.toml"), h.join(".codex"), Shape::Toml),
        c("cursor", "Cursor", "Switch it on under Settings > MCP if asked", h.join(".cursor/mcp.json"), h.join(".cursor"), Shape::Servers),
        c("vscode", "VS Code", "Choose agent mode in the chat", app.join("Code/User/mcp.json"), app.join("Code/User"), Shape::Code),
        c("windsurf", "Windsurf", "Refresh the servers in its settings", h.join(".codeium/windsurf/mcp_config.json"), h.join(".codeium/windsurf"), Shape::Servers),
        c("gemini", "Gemini CLI", "Start a new session", h.join(".gemini/settings.json"), h.join(".gemini"), Shape::Servers),
    ]
}

/// The command that starts the server, for programs not in the list.
pub fn command(root: &Path) -> (String, Vec<String>) {
    let exe = std::env::current_exe().map_or("ultra".into(), |p| p.display().to_string());
    (exe, vec!["mcp".into(), "--root".into(), root.display().to_string()])
}

/// The entry as JSON, to paste anywhere else.
pub fn snippet(root: &Path) -> String {
    let (c, a) = command(root);
    serde_json::to_string_pretty(&json!({"mcpServers": {NAME: {"command": c, "args": a}}})).unwrap()
}

impl Client {
    pub fn installed(&self) -> bool {
        self.sign.exists() || self.file.exists()
    }

    fn key(&self) -> &'static str {
        if self.shape == Shape::Code { "servers" } else { "mcpServers" }
    }

    /// Whether it knows this very program and folder.
    pub fn connected(&self, root: &Path) -> bool {
        let Ok(t) = fs::read_to_string(&self.file) else { return false };
        let (c, a) = command(root);
        if self.shape == Shape::Toml { return t.contains(&toml(&c, &a)); }
        serde_json::from_str::<Value>(&t).is_ok_and(|v| { let e = &v[self.key()][NAME]; e["command"] == json!(c) && e["args"] == json!(a) })
    }

    pub fn connect(&self, root: &Path) -> Result<(), String> {
        let (c, a) = command(root);
        if c.contains("/AppTranslocation/") { return Err("macOS runs Ultra Maker from a temporary place. Move it to the Applications folder, open it from there, and connect again".into()); }
        let old = fs::read_to_string(&self.file).unwrap_or_default();
        let by_hand = || format!("{} could not be changed safely, so it was left alone. Add this to it yourself:\n{}", self.file.display(), snippet(root));
        let new = if self.shape == Shape::Toml { without(&old).trim_end().to_string() + if old.trim().is_empty() { "" } else { "\n\n" } + &toml(&c, &a) } else {
            let mut v: Value = if old.trim().is_empty() { Value::Object(Map::new()) } else { serde_json::from_str(&old).map_err(|_| by_hand())? };
            let l = v.as_object_mut().ok_or_else(by_hand)?.entry(self.key()).or_insert_with(|| json!({}));
            let mut e = json!({"command": c, "args": a});
            if self.id == "claude" || self.shape == Shape::Code { e["type"] = json!("stdio"); }
            l.as_object_mut().ok_or_else(by_hand)?.insert(NAME.into(), e);
            serde_json::to_string_pretty(&v).unwrap() + "\n"
        };
        if new == old { return Ok(()); }
        let io = |e: std::io::Error| format!("{}: {e}", self.file.display());
        if let Some(d) = self.file.parent() { fs::create_dir_all(d).map_err(io)?; }
        if !old.is_empty() { fs::write(self.file.with_extension("before-ultra"), &old).map_err(io)?; }
        // Written beside it first, so that a full disk cannot leave half a file.
        let tmp = self.file.with_extension("ultra-new");
        fs::write(&tmp, new).map_err(io)?;
        if let Ok(m) = fs::metadata(&self.file) { let _ = fs::set_permissions(&tmp, m.permissions()); }
        fs::rename(&tmp, &self.file).map_err(io)
    }
}

/// JSON strings and lists of them are valid TOML.
fn toml(c: &str, a: &[String]) -> String {
    format!("[mcp_servers.{NAME}]\ncommand = {}\nargs = {}\nstartup_timeout_sec = 20\ntool_timeout_sec = 900\n", json!(c), json!(a))
}

/// A TOML file without our table.
fn without(t: &str) -> String {
    let (own, sub) = (format!("[mcp_servers.{NAME}]"), format!("[mcp_servers.{NAME}."));
    let mut skip = false;
    t.lines().filter(|l| { let l = l.trim(); if l.starts_with('[') { skip = l.starts_with(&own) || l.starts_with(&sub); } !skip }).map(|l| format!("{l}\n")).collect()
}

/// `ultra connect [all | name ...]`
pub fn cli(root: &Path, which: &[String]) -> Result<String, String> {
    let all = clients();
    if which.is_empty() {
        let mut t = "AI programs on this computer:\n".to_string();
        for c in &all { t += &format!("  {:<15} {}\n", c.id, if c.connected(root) { "connected" } else if c.installed() { "found, not connected" } else { "not found" }); }
        return Ok(t + "\n`ultra connect all` connects every one that was found; `ultra connect codex` just that one.\nFor any other MCP client, add:\n" + &snippet(root));
    }
    let every = which.iter().any(|w| w == "all");
    if let Some(w) = which.iter().find(|w| *w != "all" && !all.iter().any(|c| c.id == *w)) { return Err(format!("unknown program \"{w}\". Use all or {}", all.iter().map(|c| c.id).collect::<Vec<_>>().join(", "))); }
    let mut t = String::new();
    for c in all.iter().filter(|c| every && c.installed() || which.iter().any(|w| w == c.id)) {
        t += &match c.connect(root) { Ok(()) => format!("{}: connected. {}\n", c.name, c.after), Err(e) => format!("{}: {e}\n", c.name) };
    }
    if t.is_empty() { t = "none of the programs known here was found; `ultra connect` shows what to add by hand\n".into(); }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_entry_changes() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("ws");
        let l = clients_in(d.path());
        let get = |id: &str| l.iter().find(|c| c.id == id).unwrap();
        let (cl, co) = (get("claude"), get("codex"));
        fs::write(&cl.file, r#"{"numStartups": 7, "mcpServers": {"other": {"command": "x"}, "ultra": {"command": "old"}}}"#).unwrap();
        fs::create_dir_all(&co.sign).unwrap();
        fs::write(&co.file, "model = \"m\"\n\n[mcp_servers.ultra]\ncommand = \"old\"\n[mcp_servers.ultra.env]\nA = \"1\"\n[mcp_servers.b]\ncommand = \"b\"\n").unwrap();
        assert!(!cl.connected(&root) && !co.connected(&root));
        for c in [cl, co] { c.connect(&root).unwrap(); assert!(c.connected(&root)); c.connect(&root).unwrap(); }
        let v: Value = serde_json::from_str(&fs::read_to_string(&cl.file).unwrap()).unwrap();
        assert!(v["numStartups"] == 7 && v["mcpServers"]["other"]["command"] == "x");
        let t = fs::read_to_string(&co.file).unwrap();
        assert!(t.contains("model = \"m\"") && t.contains("[mcp_servers.b]\ncommand = \"b\"") && !t.contains("old") && !t.contains("A = "));
        assert_eq!(t.matches("[mcp_servers.ultra]").count(), 1);
        // A file that cannot be understood is left alone.
        let cu = get("cursor");
        fs::create_dir_all(&cu.sign).unwrap();
        fs::write(&cu.file, "{ // mine\n}").unwrap();
        assert!(cu.connect(&root).unwrap_err().contains("left alone"));
        assert_eq!(fs::read_to_string(&cu.file).unwrap(), "{ // mine\n}");
    }
}
