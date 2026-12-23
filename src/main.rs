//! Ultra Maker command line.
mod agent;
mod anim;
mod app;
mod audio;
mod editor;
mod env;
mod export;
mod fx;
mod gi;
mod gltf_in;
mod gpu;
mod ibl;
mod logs;
mod mat;
mod nav;
mod post;
mod script;
mod terrain;
mod tex;
mod ui;

use serde_json::{Value, json};
use std::path::PathBuf;

const HELP: &str = "Ultra Maker

  ultra play <game> [scene]       run a game in a window
  ultra edit <game> [scene]       open it in the editor
  ultra export <game> [folder]    make a standalone copy to share
  ultra mcp                       MCP server for Claude Code, Codex and other agents (stdio)

The same operations agents use, from a shell (images are saved to .ultra/shots):
  ultra exec <game> '<luau>'      run code in the game and print the result
  ultra look <game> [json]        render views, e.g. '{\"asset\":\"models/tree\"}'
  ultra test <game> <json steps>  playtest with simulated input
  ultra inspect <game> [json]     describe the scene
  ultra check <game>              build every asset and report errors
  ultra new <game> [template]     create a game
  ultra docs [topic | ?search]    read the manual

  --root <dir>                    folder holding games/ (default: nearest parent that has one)
";

fn main() {
    if std::env::args().len() == 1 && let Some((root, game)) = export::bundled() {
        return app::run_window(&root, Some(game), None, false);
    }
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut root = None;
    if let Some(i) = a.iter().position(|x| x == "--root") {
        a.remove(i);
        if i < a.len() { root = Some(PathBuf::from(a.remove(i))); }
    }
    let root = root.unwrap_or_else(find_root);
    let root = root.canonicalize().unwrap_or(root);
    let arg = |i: usize| a.get(i).cloned();
    let parse = |s: Option<String>| -> Value {
        match s { None => json!({}), Some(s) => serde_json::from_str(&s).unwrap_or_else(|e| { eprintln!("not valid JSON: {e}"); std::process::exit(2) }) }
    };
    let with_game = |mut v: Value| { if let Some(g) = arg(1) { v["game"] = json!(g); } v };
    let (op, v) = match arg(0).as_deref() {
        Some("engine") => return agent::serve(&root),
        Some("mcp") => return agent::mcp::serve(&root),
        Some("play") => return app::run_window(&root, arg(1), arg(2), false),
        Some("export") => {
            match export::run(&root, &arg(1).unwrap_or_default(), arg(2)) { Ok(t) => println!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
            return;
        }
        Some("edit") => return app::run_window(&root, arg(1), arg(2), true),
        Some("exec") => ("exec", with_game(json!({"code": arg(2).unwrap_or_default()}))),
        Some("look") => ("look", with_game(parse(arg(2)))),
        Some("test") => ("play", with_game(match parse(arg(2)) { Value::Array(s) => json!({"steps": s}), v => v })),
        Some("inspect") => ("inspect", with_game(parse(arg(2)))),
        Some("check") => ("project", with_game(json!({"action": "check"}))),
        Some("new") => ("project", { let mut v = with_game(json!({"action": "new"})); if let Some(t) = arg(2) { v["template"] = json!(t); } v }),
        Some("list") => ("project", json!({"action": "list"})),
        Some("docs") => ("docs", match arg(1) { None => json!({}), Some(s) => match s.strip_prefix('?') { Some(q) => json!({"search": q}), None => json!({"topic": s}) } }),
        _ => { print!("{HELP}"); return }
    };
    let r = agent::Session::new(&root).run(op, v);
    println!("{}", r.text);
    let dir = root.join(".ultra/shots");
    for (i, im) in r.images.iter().enumerate() {
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join(format!("{op}-{i}.jpg"));
        if std::fs::write(&f, im).is_ok() { println!("image: {}", f.display()); }
    }
    // Skip GPU teardown: drivers can take seconds and nothing is left to save.
    std::process::exit(r.error as i32);
}

fn find_root() -> PathBuf {
    let here = std::env::current_dir().unwrap_or_default();
    here.ancestors().find(|d| d.join("games").is_dir()).map(Into::into).unwrap_or(here)
}
