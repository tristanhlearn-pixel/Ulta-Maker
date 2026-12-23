# Ultra Maker

A native 3D game engine in Rust, built to be driven by AI agents. You describe the game; Claude or Codex writes it, looks at renders of it, plays it, and fixes what is wrong.

Models, textures, materials, animation, particles, sound and gameplay are all plain text (Luau and WGSL), so an agent can make or change anything, and every game hot-reloads.

## Set up
1. Install [Rust](https://rustup.rs). On Linux also: `sudo apt install clang mold libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`
2. Build once: `cargo build --release` (the first build takes several minutes)
3. Play one of the samples (on Windows, type `.\ultra` instead of `./ultra`):
   - `./ultra play blacksite`: realistic body-cam shooter, forest and derelict facility
   - `./ultra play longshadow`: open world with gliding, wolves and a moving sun
   - `./ultra play neon`: top-down waves in a rain-soaked city

A GPU with Vulkan, Metal or DirectX 12 is needed for real-time speed.

## Use it with an agent
**Claude Code**: run `claude` in this folder and approve the `ultra` server when asked.
**Codex**: run `codex` in this folder and trust the project. It reads `.codex/config.toml`.

On Windows, change the command in `.mcp.json` to `"cmd"` with `"args": ["/c", "ultra.cmd", "mcp"]`, and the same in `.codex/config.toml`.

Then ask for what you want: *"Make a top-down shooter in a flooded city at night"*, *"the oak looks flat, give it more branches"*.

## Commands
| | |
|---|---|
| `./ultra play <game> [scene]` | play in a window |
| `./ultra edit <game>` | editor: scene tree, inspector, move/rotate/scale handles, live settings, console |
| `./ultra new <game> [template]` | start a game from `empty`, `fps`, `topdown` or `openworld` |
| `./ultra check <game>` | build every asset and list errors |
| `./ultra export <game> [folder]` | make a standalone copy to share |
| `./ultra docs [page]` | the manual |

With the editor open, click something and tell your agent "make this taller": it can see your selection and any changes you made by hand.

## What is in the box
- **Modelling**: polygon tools, sculpting with signed distance fields, watertight booleans, bevels, automatic LODs, fracture, automatic skinning, glTF import
- **Surfaces**: GPU-generated PBR textures, custom shader code for surface, vertex and lighting, decals
- **Light**: baked bounced light and reflections from a built-in path tracer, light shafts, physical or painted skies
- **Worlds**: endless or eroded terrain streamed around the player, tens of thousands of scattered plants and rocks
- **Motion**: skeletal animation with layers, masks and IK, ragdolls, GPU particles, physics, destruction
- **The rest**: synthesised or recorded sound, music, interface, navigation, save games

## Layout
`games/` your games · `library/` shared assets · `templates/` starting points · `docs/` manual · `src/`, `crates/ugeo/` the engine

Environment variables: `ULTRA_TEXTURES=1024` caps texture size on slow machines, `ULTRA_LOG=info` prints more, `ULTRA_MUTE=1` disables sound.
