# Working in this repository

Ultra Maker is a native Rust game engine that AI agents drive through the `ultra` MCP server. There are two kinds of work here; tell them apart first.

## Making or changing a game (most requests)
Games are Luau and WGSL text in `games/<name>/`. No Rust and no compiling.
1. Read the manual through the `docs` tool: `start` first, then the page for each system before you use it. The same pages are in `docs/`.
2. Create games with `project` action `new`. Edit files directly; the engine reloads them.
   The `files` tool writes, builds, checks and shows in one step. Every state is kept: `project` actions `history` and `restore`.
3. Look at everything you make with `look`, and play it with `play`. Fix what you see. Report only what you have checked this way.
   Read the placement notes that come with a scene: they name what floats, sinks or overlaps, which pictures hide. `look` with `grid` and `names` shows coordinates.
4. Finish with `project` action `review`, and have a fresh agent fill in its scorecard.

Aim high: bevelled models with baked masks, layered textures, readable silhouettes, deliberate lighting, sound and feedback for every action. Read `docs library` before making a material, effect or screen filter: over a hundred are ready, and `{ base = "lava", uniforms = {...} }` makes a variant. Do not model humans; use the `droid` or creatures.

Without MCP, the same tools work from a shell: `./ultra look mygame '{"asset":"models/tree"}'`, `./ultra test mygame '[{"wait":1},{"shot":"a"}]'`, `./ultra exec mygame 'return world.time'`, `./ultra check mygame`, `./ultra docs start`. Images are written to `.ultra/shots/`.

## Changing the engine
- `crates/ugeo`: geometry kernel, no engine dependency. Test with `cargo test -p ugeo`.
- `src/script`: Luau VM, bindings and `prelude.luau`; `more/*.luau` beside it: menu, saves, subtitles, game feel, cameras, brains, story, warm-up. They add themselves through the lists in `inner`. `src/agent`: tools and MCP. `src/shaders`: WGSL and WESL templates.
- `src/{mat,tex,fx,post,terrain,env,anim,audio,ui,nav,net,sim}.rs`: one system each (`sim`: vehicles, water, rope, cloth). `src/live.rs`: live bounced light, traced on spare cores; `src/gi.rs` and `src/ibl.rs`: baked light. `src/{gltf,fbx}_in.rs`: import.
- `src/connect.rs`: puts the MCP server into other programs' settings. `src/agent/{files,history,perf,place,marks,review,find}.rs`: the tools behind it. `src/warm.rs`: the loading screen that prepares everything a game names.
- `src/studio`: the application (start page, editor, asset browser, assistant). `src/{export,pack,zip,home}.rs`: exports, the files built into the program, the user's folder.
- Bevy is pinned to 0.20; its source in `~/.cargo/registry` is the reliable reference.
- New options go through `Opts` so typos are reported, and get a line in `docs/`. Code samples in `docs/` marked `run` or `file=` are executed by `cargo test`, so keep them working.
- Tests: `cargo test -p ugeo` (geometry), `cargo test --test engine` (tools, manual samples), `cargo test --test games` (bots play every shipped game to the end; several minutes). Run the last one after touching scripts, physics or navigation.
- `ULTRA_LIMITS=low` imposes the limits of older Macs; run anything that adds shader bindings with it.
- Finished models are cached in `.ultra/cache`. Raise `Shape::VERSION` in `src/script/assets.rs` when the way meshes are built changes.
- Without a GPU the first render takes 10-30 s while shaders compile on the CPU. That is normal.
