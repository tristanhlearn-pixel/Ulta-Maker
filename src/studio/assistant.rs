//! Runs the user's own Claude Code or Codex from inside the editor, told what is open and selected.
use super::theme;
use bevy_egui::egui::{self, RichText};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, mpsc};

#[derive(Clone, Copy, PartialEq)]
pub enum Agent {
    Claude,
    Codex,
}

impl Agent {
    fn program(self) -> &'static str {
        if self == Agent::Claude { "claude" } else { "codex" }
    }
    fn name(self) -> &'static str {
        if self == Agent::Claude { "Claude" } else { "Codex" }
    }
}

pub enum Line {
    You(String),
    Said(String),
    Did(String),
    Problem(String),
}

enum Event {
    Line(Line),
    Session(String),
    End,
}

pub struct Assistant {
    pub agent: Agent,
    pub input: String,
    pub lines: Vec<Line>,
    session: [Option<String>; 2],
    run: Option<(Child, Mutex<mpsc::Receiver<Event>>)>,
    found: [Option<PathBuf>; 2],
}

/// Finds a program the way a shell would, including `.cmd` launchers on Windows.
fn find(name: &str) -> Option<PathBuf> {
    let ends: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    // An application started from the Finder or a desktop icon does not get the shell's PATH.
    let home = crate::home::user_home();
    dirs.extend([".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", "bin"].map(|d| home.join(d)));
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs.into_iter().flat_map(|d| ends.iter().map(move |e| d.join(format!("{name}{e}")))).find(|f| f.is_file())
}

/// One line of an agent's JSON output as something to show.
fn read(agent: Agent, v: &Value) -> Vec<Event> {
    let mut out = Vec::new();
    let text = |s: &str| Event::Line(Line::Said(s.trim().into()));
    match agent {
        Agent::Claude => {
            if let Some(s) = v["session_id"].as_str() { out.push(Event::Session(s.into())); }
            if v["type"] == "assistant" {
                for c in v["message"]["content"].as_array().into_iter().flatten() {
                    match c["type"].as_str() {
                        Some("text") => if let Some(t) = c["text"].as_str().filter(|t| !t.trim().is_empty()) { out.push(text(t)); },
                        Some("tool_use") => out.push(Event::Line(Line::Did(describe(c["name"].as_str().unwrap_or("tool"), &c["input"])))),
                        _ => {}
                    }
                }
            }
            if v["type"] == "result" && v["is_error"] == true { out.push(Event::Line(Line::Problem(v["result"].as_str().unwrap_or("Claude stopped with an error").into()))); }
        }
        Agent::Codex => {
            if let Some(s) = v["thread_id"].as_str() { out.push(Event::Session(s.into())); }
            let i = &v["item"];
            if v["type"] == "item.completed" && i["type"] == "agent_message" { if let Some(t) = i["text"].as_str() { out.push(text(t)); } }
            if v["type"] == "item.started" { let n = i["tool"].as_str().or(i["type"].as_str()).unwrap_or("tool"); if n != "reasoning" && n != "agent_message" { out.push(Event::Line(Line::Did(describe(n, i)))); } }
            if v["type"] == "error" || v["type"] == "turn.failed" { out.push(Event::Line(Line::Problem(v["message"].as_str().or(v["error"]["message"].as_str()).unwrap_or("Codex stopped with an error").into()))); }
        }
    }
    out
}

/// "look models/tree" says more than a tool's full name and arguments.
fn describe(name: &str, input: &Value) -> String {
    let short = name.rsplit("__").next().unwrap_or(name).to_lowercase();
    let what = ["asset", "file_path", "path", "topic", "pattern", "command", "game", "description"].iter().find_map(|k| input[*k].as_str()).unwrap_or("");
    let what: String = what.chars().take(80).collect();
    format!("{short} {what}").trim().into()
}

/// The little Markdown that agents write: bold, code, headings and lists.
fn rich(text: &str) -> egui::text::LayoutJob {
    use egui::{Color32, FontId, TextFormat};
    let mut job = egui::text::LayoutJob::default();
    let plain = Color32::from_gray(214);
    let mut fence = false;
    for (n, line) in text.lines().enumerate() {
        if n > 0 { job.append("\n", 0.0, TextFormat::default()); }
        if line.trim_start().starts_with("```") { fence = !fence; continue; }
        if fence { job.append(line, 0.0, TextFormat::simple(FontId::monospace(12.5), theme::ACCENT)); continue; }
        let body = line.trim_start();
        let pad = (line.len() - body.len()) as f32 * 4.0;
        let (body, head) = match body.trim_start_matches('#') { b if b.len() < body.len() && b.starts_with(' ') => (b.trim(), true), _ => (body, false) };
        let (body, pad) = match body.strip_prefix("- ").or(body.strip_prefix("* ")) { Some(b) => { job.append("\u{2022}  ", pad + 6.0, TextFormat::simple(FontId::proportional(14.0), theme::DIM)); (b, 0.0) } None => (body, pad) };
        let mut lead = pad;
        for (i, code) in body.split('`').enumerate() {
            // Marks inside code are part of the code.
            if i % 2 == 1 { job.append(code, lead, TextFormat::simple(FontId::monospace(12.5), theme::ACCENT)); lead = 0.0; continue; }
            for (k, part) in code.split("**").enumerate() {
                if part.is_empty() { continue; }
                job.append(part, lead, TextFormat::simple(FontId::proportional(14.0), if head || k % 2 == 1 { Color32::WHITE } else { plain }));
                lead = 0.0;
            }
        }
    }
    job
}

impl Assistant {
    pub fn new() -> Self {
        let found = [find("claude"), find("codex")];
        Assistant { agent: if found[0].is_none() && found[1].is_some() { Agent::Codex } else { Agent::Claude }, input: String::new(), lines: vec![], session: [None, None], run: None, found }
    }

    pub fn busy(&self) -> bool {
        self.run.is_some()
    }

    fn start(&mut self, root: &Path, context: &str) {
        let ask = std::mem::take(&mut self.input);
        let k = self.agent as usize;
        let Some(exe) = self.found[k].clone() else { return };
        self.lines.push(Line::You(ask.trim().into()));
        let prompt = format!("[Ultra Maker editor, live window]\n{context}\n(inspect, look and exec with live: true act on this window. Files you change reload in it by themselves.)\n\n{}", ask.trim());
        let mut c = Command::new(exe);
        match self.agent {
            Agent::Claude => {
                c.args(["-p", "--output-format", "stream-json", "--verbose", "--permission-mode", "acceptEdits", "--mcp-config", ".mcp.json", "--allowedTools", "mcp__ultra"]);
                if let Some(s) = &self.session[k] { c.args(["--resume", s]); }
            }
            Agent::Codex => {
                c.args(["exec"]);
                if let Some(s) = &self.session[k] { c.args(["resume", s]); }
                c.args(["--json", "--sandbox", "workspace-write", "--skip-git-repo-check", "-"]);
            }
        }
        // The request goes in through stdin: it may be long, and nothing in it can be read as an option.
        c.current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let mut p = match c.spawn() { Ok(p) => p, Err(e) => { self.lines.push(Line::Problem(format!("could not start {}: {e}", self.agent.name()))); return; } };
        if let Some(mut i) = p.stdin.take() { let _ = std::io::Write::write_all(&mut i, prompt.as_bytes()); }
        let (tx, rx) = mpsc::channel();
        let (o, mut e, agent) = (p.stdout.take().unwrap(), p.stderr.take().unwrap(), self.agent);
        std::thread::spawn(move || {
            let err = std::thread::spawn(move || { let mut s = String::new(); let _ = e.read_to_string(&mut s); s });
            let mut any = false;
            for l in BufReader::new(o).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                for ev in read(agent, &v) { any |= matches!(ev, Event::Line(_)); if tx.send(ev).is_err() { return; } }
            }
            let err = err.join().unwrap_or_default();
            if !any { let _ = tx.send(Event::Line(Line::Problem(if err.trim().is_empty() { "it ended without an answer".into() } else { err.trim().chars().take(900).collect() }))); }
            let _ = tx.send(Event::End);
        });
        self.run = Some((p, Mutex::new(rx)));
    }

    pub fn stop(&mut self) {
        if let Some((mut p, _)) = self.run.take() {
            let _ = p.kill();
            let _ = p.wait();
            self.lines.push(Line::Problem("stopped".into()));
        }
    }

    pub fn poll(&mut self) {
        let Some((_, rx)) = &self.run else { return };
        let got: Vec<Event> = rx.lock().unwrap().try_iter().collect();
        for e in got {
            match e {
                Event::Line(l) => self.lines.push(l),
                Event::Session(s) => self.session[self.agent as usize] = Some(s),
                Event::End => { if let Some((mut p, _)) = self.run.take() { let _ = p.wait(); } }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path, context: &str) {
        if self.found.iter().all(Option::is_none) {
            ui.add_space(8.0);
            ui.label("Build with an AI right here.");
            ui.label(RichText::new("Install Claude Code (npm install -g @anthropic-ai/claude-code) or Codex (npm install -g @openai/codex), sign in once in a terminal, then come back.").color(theme::DIM));
            if ui.button("Look again").clicked() { self.found = [find("claude"), find("codex")]; }
            return;
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.busy(), |ui| for a in [Agent::Claude, Agent::Codex] { ui.add_enabled_ui(self.found[a as usize].is_some(), |ui| { if ui.selectable_label(self.agent == a, a.name()).clicked() { self.agent = a; } }); });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!self.busy() && !self.lines.is_empty(), egui::Button::new("New chat")).clicked() { self.lines.clear(); self.session[self.agent as usize] = None; }
                if self.busy() { if ui.button("Stop").clicked() { self.stop(); } ui.spinner(); }
            });
        });
        let h = ui.available_height() - 62.0;
        egui::ScrollArea::vertical().id_salt("chat").max_height(h).stick_to_bottom(true).auto_shrink(false).show(ui, |ui| {
            if self.lines.is_empty() { ui.label(RichText::new("Say what you want: \"make this crate metal\", \"add rain and puddles\", \"write a boss that throws cars\". It knows what is open and what you have selected.").color(theme::DIM)); }
            for l in &self.lines {
                match l {
                    Line::You(t) => { ui.add_space(6.0); ui.label(RichText::new(t).color(theme::ACCENT)); }
                    Line::Said(t) => { ui.label(rich(t)); }
                    Line::Did(t) => { ui.label(RichText::new(format!("   {t}")).color(theme::DIM).small()); }
                    Line::Problem(t) => { ui.label(RichText::new(t).color(theme::BAD)); }
                }
            }
        });
        ui.horizontal(|ui| {
            let r = ui.add_sized([ui.available_width() - 84.0, 52.0], egui::TextEdit::multiline(&mut self.input).hint_text("What should change?").desired_rows(2));
            let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            let ready = !self.busy() && !self.input.trim().is_empty() && self.found[self.agent as usize].is_some();
            if (ui.add_enabled(ready, egui::Button::new("Send").min_size(egui::vec2(72.0, 52.0))).clicked() || enter) && ready { self.start(root, context); }
        });
    }
}

impl Drop for Assistant {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn agent_output_becomes_readable_lines() {
        let c = read(Agent::Claude, &json!({"type": "assistant", "session_id": "s1", "message": {"content": [{"type": "text", "text": " Done. "}, {"type": "tool_use", "name": "mcp__ultra__look", "input": {"asset": "models/tree"}}]}}));
        assert!(matches!(&c[0], Event::Session(s) if s == "s1") && matches!(&c[1], Event::Line(Line::Said(t)) if t == "Done.") && matches!(&c[2], Event::Line(Line::Did(t)) if t == "look models/tree"));
        let c = read(Agent::Codex, &json!({"type": "item.completed", "item": {"type": "agent_message", "text": "Hi"}}));
        assert!(matches!(&c[0], Event::Line(Line::Said(t)) if t == "Hi"));
        assert!(matches!(&read(Agent::Claude, &json!({"type": "result", "is_error": true, "result": "no login"}))[0], Event::Line(Line::Problem(t)) if t == "no login"));
    }
}
