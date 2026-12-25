//! Ultra Maker command line.
mod agent;
mod anim;
mod app;
mod connect;
mod audio;
mod env;
mod export;
mod home;
mod pack;
mod zip;
mod fx;
mod gi;
mod live;
mod fbx_in;
mod gltf_in;
mod gpu;
mod ibl;
mod logs;
mod mat;
mod nav;
mod net;
mod post;
mod script;
mod sim;
mod studio;
mod terrain;
mod tex;
mod ui;
mod warm;

use serde_json::{Value, json};
use std::path::PathBuf;

const HELP: &str = "Ultra Maker

  ultra                           open the application
  ultra play <game> [scene]       run a game in a window
  ultra edit <game> [scene]       open it in the editor
  ultra export <game> [windows] [mac] [linux] [all] [folder]
                                  make a program to give to people
  ultra connect [all | program]   let the AI programs on this computer use the engine
  ultra mcp                       the MCP server they start (stdio)

The same operations agents use, from a shell (images are saved to .ultra/shots):
  ultra exec <game> '<luau>'      run code in the game and print the result
  ultra look <game> [json]        render views, e.g. '{\"asset\":\"models/tree\"}'
  ultra test <game> <json steps>  playtest with simulated input
  ultra inspect <game> [json]     describe the scene
  ultra check <game>              build every asset and report errors
  ultra new <game> [template]     create a game
  ultra files <game> <json>       write, edit, read or search files, and see what was written
  ultra docs [topic | ?search]    read the manual

  --root <dir>                    folder holding games/ (default: nearest parent that has one)
";

fn main() {
    // An exported game is this same program with a game attached.
    match home::bundled() {
        Ok(Some(b)) => return app::run_bundle(b),
        Ok(None) => {}
        Err(e) => { eprintln!("{e}"); std::process::exit(1) }
    }
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    // macOS passes this to applications started from the Finder.
    a.retain(|x| !x.starts_with("-psn_"));
    let mut root = None;
    if let Some(i) = a.iter().position(|x| x == "--root") {
        a.remove(i);
        if i < a.len() { root = Some(PathBuf::from(a.remove(i))); }
    }
    let root = root.unwrap_or_else(home::find_root);
    let root = std::path::absolute(&root).unwrap_or(root);
    if let Err(e) = home::prepare(&root) { eprintln!("{e}"); }
    let arg = |i: usize| a.get(i).cloned();
    let parse = |s: Option<String>| -> Value {
        match s { None => json!({}), Some(s) => serde_json::from_str(&s).unwrap_or_else(|e| { eprintln!("not valid JSON: {e}"); std::process::exit(2) }) }
    };
    let with_game = |mut v: Value| { if let Some(g) = arg(1) { v["game"] = json!(g); } v };
    let (op, v) = match arg(0).as_deref() {
        None => { hide_console(); return app::run_studio(&root, None, None) }
        Some("engine") => return agent::serve(&root),
        Some("mcp") => return agent::mcp::serve(&root),
        Some("play") => return app::run_window(&root, arg(1), arg(2)),
        Some("export") => {
            match export::command(&root, &a[1..]) { Ok(t) => print!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
            return;
        }
        Some("connect") => {
            match connect::cli(&root, &a[1..]) { Ok(t) => print!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
            return;
        }
        Some("package") => {
            match export::package(&PathBuf::from(arg(1).unwrap_or_default()), &PathBuf::from(arg(2).unwrap_or("dist".into()))) { Ok(t) => print!("{t}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
            return;
        }
        Some("edit") => return app::run_studio(&root, arg(1), arg(2)),
        Some("exec") => ("exec", with_game(json!({"code": arg(2).unwrap_or_default()}))),
        Some("look") => ("look", with_game(parse(arg(2)))),
        Some("test") => ("play", with_game(match parse(arg(2)) { Value::Array(s) => json!({"steps": s}), v => v })),
        Some("inspect") => ("inspect", with_game(parse(arg(2)))),
        Some("files") => ("files", with_game(parse(arg(2)))),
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

/// Windows opens a console for programs like this one. When it was opened only for us, by a double
/// click, it is in the way.
fn hide_console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleProcessList(list: *mut u32, len: u32) -> u32;
            fn FreeConsole() -> i32;
        }
        let mut l = [0u32; 2];
        // SAFETY: the list is as long as stated, and nothing here keeps a console handle.
        unsafe { if GetConsoleProcessList(l.as_mut_ptr(), 2) == 1 { FreeConsole(); } }
    }
}
