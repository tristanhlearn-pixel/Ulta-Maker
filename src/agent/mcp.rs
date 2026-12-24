//! Model Context Protocol server over stdio.
//!
//! It answers the handshake immediately and starts the renderer only when a tool needs it, because
//! Codex gives servers ten seconds to start. The engine runs in a child process, so a GPU fault or
//! crash costs one tool call instead of the whole session.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub struct Client {
    root: PathBuf,
    proc_: Option<(Child, ChildStdin, BufReader<ChildStdout>)>,
}

impl Client {
    pub fn new(root: &Path) -> Self {
        Client { root: root.into(), proc_: None }
    }

    pub fn call(&mut self, op: &str, mut args: Value) -> Value {
        if args.as_object_mut().and_then(|a| a.remove("live")) == Some(json!(true)) {
            return crate::studio::ask(&self.root, op, &args).unwrap_or_else(|e| json!({"text": format!("ERROR {e}"), "error": true, "images": []}));
        }
        for _ in 0..2 {
            let fresh = self.proc_.is_none();
            if fresh {
                let exe = std::env::current_exe().expect("own path");
                match Command::new(exe).arg("engine").arg("--root").arg(&self.root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(if std::env::var_os("ULTRA_DEBUG").is_some() { Stdio::inherit() } else { Stdio::null() }).spawn() {
                    Ok(mut c) => { let (i, o) = (c.stdin.take().unwrap(), BufReader::new(c.stdout.take().unwrap())); self.proc_ = Some((c, i, o)); }
                    Err(e) => return json!({"text": format!("could not start the engine: {e}"), "error": true, "images": []}),
                }
            }
            let (_, i, o) = self.proc_.as_mut().unwrap();
            let sent = writeln!(i, "{}", json!({"op": op, "args": args})).and_then(|_| i.flush());
            let mut line = String::new();
            if sent.is_ok() && o.read_line(&mut line).is_ok_and(|n| n > 0) {
                return serde_json::from_str(&line).unwrap_or_else(|e| json!({"text": format!("engine sent garbage: {e}"), "error": true, "images": []}));
            }
            let status = self.proc_.take().and_then(|(mut c, ..)| c.wait().ok());
            // A process that died while idle is simply restarted; one that died on this request is reported.
            if fresh || sent.is_ok() {
                return json!({"text": format!("The engine crashed while running this ({}). It restarts on the next call. Set ULTRA_DEBUG=1 to see its output.", status.map_or("unknown".into(), |s| s.to_string())), "error": true, "images": []});
            }
        }
        json!({"text": "the engine keeps exiting", "error": true, "images": []})
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some((mut c, i, _)) = self.proc_.take() {
            drop(i);
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

const INSTRUCTIONS: &str = "Ultra Maker: a native 3D game engine you drive with code. Games live in games/<name>/ as Luau and WGSL text files; edit them with your normal file tools and the engine reloads them on the next call.

Work in this loop: edit files, `look` at the result, fix what looks wrong, `play` it with scripted input, repeat. Never call visual work done without looking at it.

- Start with `docs` (no arguments lists topics; read `start` first, then the topic you need).
- `exec` runs Luau in the live game: query state, try an idea, spawn things. Prefer one exec that does several things over many small calls.
- `look` renders the game view, any viewpoint, one entity, or one asset alone (asset: \"models/tree\").
- `play` runs the game with simulated input and returns shots, logs and pass/fail checks.
- `inspect` lists what is in the scene as text, which is cheaper than an image when you need positions or state.
- `project` creates games, lists them, and `check` builds every asset to catch errors.

When the user has the editor open (`./ultra edit <game>`), `live: true` on `exec`, `look` and `inspect` works on that window. `inspect` with `live: true` tells you what they have selected (\"this\", \"that one\") and any changes they made by hand, which you should write into the files.

Units are metres, degrees and seconds; Y is up and -Z is forward.";

pub fn tools() -> Value {
    let game = json!({"type": "string", "description": "Folder in games/. Defaults to the one used last."});
    let scene = json!({"type": "string", "description": "Scene to load. Defaults to the current one."});
    let view = json!({"anyOf": [{"type": "string"}, {"type": "object", "properties": {"pos": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}, "look": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}}, "required": ["pos", "look"]}]});
    json!([
        {"name": "docs", "description": "Read the engine manual. No arguments: list topics. topic: one page, or one section as \"page#section\". search: matching sections. Read \"start\" before your first game, and the relevant topic before using a system for the first time.",
         "annotations": {"readOnlyHint": true, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"topic": {"type": "string"}, "search": {"type": "string"}}}},
        {"name": "exec", "description": "Run Luau in the live game and return the value. Has the full API (world, input, geo, sdf, poly, noise). An expression or statements with `return`. print() output and errors come back too. State persists between calls until files change or `fresh` is set. Example: return #world.all(\"enemy\"), world.find(\"player\").pos",
         "annotations": {"destructiveHint": false, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"code": {"type": "string"}, "game": game, "scene": scene, "fresh": {"type": "boolean", "description": "Restart the scene first."}, "run": {"type": "number", "description": "Seconds of game time to simulate afterwards."}, "shot": {"type": "boolean", "description": "Also return a picture of the game view."}, "live": {"type": "boolean", "description": "Use the editor window the user has open instead of the private engine."}}, "required": ["code"]}},
        {"name": "look", "description": "Render and return images. By default the current game view. entity: frame one entity from several sides. asset: show one asset alone in a studio, e.g. \"models/tree\", \"materials/brick\", \"textures/brick\", \"fx/explosion\" (a film strip over time), \"post/noir\", \"sounds/shot\" (waveform and spectrogram), \"files/car.glb\"; \"materials/*\" or \"fx/fire, fx/smoke\" shows several side by side; for animations use asset \"anims/run\" with anim set to a model name to get a film strip. Several views come back as one labelled sheet.",
         "annotations": {"readOnlyHint": true, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"live": {"type": "boolean", "description": "Use the editor window the user has open instead of the private engine."}, "game": game, "scene": scene, "entity": {"type": "string"}, "asset": {"type": "string"}, "params": {"type": "object", "description": "Model parameters for the asset preview."}, "anim": {"type": "string"}, "views": {"type": "array", "items": view, "maxItems": 12, "description": "Names (game, front, back, left, right, top, bottom, three-quarter, three-quarter-back, low, high) or {pos, look}."}, "mode": {"type": "string", "enum": ["lit", "wireframe", "colliders"]}, "distance": {"type": "number", "description": "Camera distance for named views."}, "frames": {"type": "integer", "description": "Frames in an animation or effect strip."}, "seconds": {"type": "number", "description": "Length of an effect strip."}, "size": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2}, "high": {"type": "boolean", "description": "Wait for temporal effects to converge (slower)."}, "fresh": {"type": "boolean"}}}},
        {"name": "play", "description": "Playtest: run the game with simulated input at a fixed 60 steps per second. steps run in order: {wait:1} | {hold:[\"W\",\"Shift\"], for:2} | {tap:\"Space\"} | {press:\"W\"} | {release:\"W\"} | {look:[yawDegrees,pitchDegrees], for:0.3} | {cursor:[0.5,0.5]} | {wheel:1} | {shot:\"label\"} | {log:[\"expr\"]} | {expect:\"world.find('door').open\"} | {until:\"expr\", for:10} | {exec:\"code\"}. Returns a timeline of logs and pass/fail checks plus the shots. Restarts the scene first unless fresh is false.",
         "annotations": {"destructiveHint": false, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"game": game, "scene": scene, "steps": {"type": "array", "items": {"type": "object"}}, "fresh": {"type": "boolean"}, "size": {"type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2}}, "required": ["steps"]}},
        {"name": "inspect", "description": "Describe the running scene as text: entities (repeats are counted), positions, bodies, triangle counts, sun and camera. entity: every property and script variable of one entity. asset: \"models/x\" gives size, LODs, parts, bones and clips. Filter with tag or near:[x,y,z,radius].",
         "annotations": {"readOnlyHint": true, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"live": {"type": "boolean", "description": "Use the editor window the user has open instead of the private engine."}, "game": game, "scene": scene, "entity": {"type": "string"}, "asset": {"type": "string"}, "tag": {"type": "string"}, "near": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4}, "all": {"type": "boolean"}}}},
        {"name": "project", "description": "Manage games. action \"list\"; \"new\" with game and template (empty, fps, topdown, openworld); \"check\" builds every asset in the game and reports all errors at once.",
         "annotations": {"destructiveHint": false, "openWorldHint": false},
         "inputSchema": {"type": "object", "properties": {"action": {"type": "string", "enum": ["list", "new", "check"]}, "game": game, "template": {"type": "string"}}, "required": ["action"]}}
    ])
}

pub fn serve(root: &Path) {
    let mut client = Client::new(root);
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = m.get("id").filter(|i| !i.is_null()).cloned() else { continue };
        let p = &m["params"];
        let result = match m["method"].as_str().unwrap_or_default() {
            "initialize" => Ok(json!({"protocolVersion": p["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "ultra-maker", "title": "Ultra Maker", "version": env!("CARGO_PKG_VERSION")}, "instructions": INSTRUCTIONS})),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => {
                let name = p["name"].as_str().unwrap_or_default();
                if tools().as_array().unwrap().iter().any(|t| t["name"] == name) {
                    let args = if p["arguments"].is_null() { json!({}) } else { p["arguments"].clone() };
                    // The manual needs no renderer.
                    let r = if name == "docs" { super::Session::new(root).run("docs", args).to_json() } else { client.call(name, args) };
                    let mut content = vec![json!({"type": "text", "text": r["text"]})];
                    content.extend(r["images"].as_array().into_iter().flatten().map(|i| json!({"type": "image", "data": i, "mimeType": "image/jpeg"})));
                    Ok(json!({"content": content, "isError": r["error"]}))
                } else {
                    Err(json!({"code": -32602, "message": format!("unknown tool {name}")}))
                }
            }
            m => Err(json!({"code": -32601, "message": format!("method {m} is not supported")})),
        };
        let msg = match result { Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}), Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}) };
        if writeln!(out, "{msg}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}
