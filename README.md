# Ultra Maker

A native 3D game engine in Rust, built to be driven by AI agents. You describe the game; Claude or Codex writes it, looks at renders of it, plays it, and fixes what is wrong.

Models, textures, materials, animation, particles, sound and gameplay are all plain text (Luau and WGSL), so an agent can make or change anything, and every game hot-reloads.

## The application
Open Ultra Maker and you get a start page with your games. Open one to edit it:

- **Scene**: click things, move them with handles, change their values, drop in models, materials and effects from the asset browser, change sun, sky and lens. Undo, redo and save.
- **Modelling**: *+ Add > Shape by hand* opens a modelling view: click faces, then extrude, inset, round, cut, move, turn, scale or paint them. Every step stays editable, and is saved as readable code that an AI can carry on from.
- **Files**: every model, material, texture and effect is a short text file. Open one and a picture of the result sits beside it, with sliders for its values.
- **Assistant**: talk to Claude or Codex inside the window. It knows what is open and what you have selected.
- **Play** runs the game right there. **Export** turns it into one `.exe` for Windows, one application for Mac and one file for Linux, whichever computer you are on. Players need nothing else.

Four sample games come with it: `blacksite` (body-cam shooter), `longshadow` (open world), `neon` (top-down waves) and `sandbox`.

### Getting it
Every push builds ready-to-run downloads: open the latest green run under **Actions**, and take `Ultra-Maker-Windows`, `Ultra-Maker-Mac` or `Ultra-Maker-Linux` at the bottom (you need to be signed in to GitHub).

The programs are not signed with a paid certificate, so the first start asks for confirmation. Windows: *More info*, then *Run anyway*. Mac: open it once, then *System Settings > Privacy & Security > Open Anyway*. The same goes for games you export.

### Building it yourself
1. Install [Rust](https://rustup.rs). On Linux also: `sudo apt install g++ pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`
2. `cargo build --release` (the first build takes several minutes), then `./ultra` (on Windows `.\ultra`)

A GPU with Vulkan, Metal or DirectX 12 is needed for real-time speed.

## Use it with an agent
Besides the assistant in the window, any agent can drive the engine from its own terminal.

**Claude Code**: run `claude` in the Ultra Maker folder and approve the `ultra` server when asked.
**Codex**: run `codex` in the same folder and trust the project.

The downloaded application writes the settings both need into its folder (`Ultra Maker` in your home folder). In a copy of this repository on Windows, change the command in `.mcp.json` to `"cmd"` with `"args": ["/c", "ultra.cmd", "mcp"]`, and the same in `.codex/config.toml`.

Then ask for what you want: *"Make a top-down shooter in a flooded city at night"*, *"the oak looks flat, give it more branches"*. With the application open, click something and say "make this taller": the agent sees your selection and the changes you made by hand.

## Commands
| | |
|---|---|
| `./ultra` | open the application |
| `./ultra edit <game>` | open it with one game |
| `./ultra play <game> [scene]` | play in a window |
| `./ultra new <game> [template]` | start a game from `empty`, `fps`, `topdown` or `openworld` |
| `./ultra check <game>` | build every asset and list errors |
| `./ultra export <game> [windows] [mac] [linux] [all]` | make programs to give to people |
| `./ultra docs [page]` | the manual; `docs library` lists everything ready to use |

## What is in the box
- **Modelling**: polygon tools, sculpting with signed distance fields, watertight booleans, bevels, automatic LODs, fracture, automatic skinning, glTF import
- **Surfaces**: GPU-generated PBR textures, custom shader code for surface, vertex and lighting, decals
- **Library**: over a hundred ready-made materials, effects, screen filters, textures and sounds, each adjustable without copying: force fields, holograms, lava, glass, car paint, fire, lightning, ink outlines, night vision...
- **Light**: baked bounced light and reflections from a built-in path tracer, light shafts, physical or painted skies
- **Worlds**: endless or eroded terrain streamed around the player, tens of thousands of scattered plants and rocks
- **Motion**: skeletal animation with layers, masks and IK, ragdolls, GPU particles, physics, destruction
- **The rest**: synthesised or recorded sound, music, interface, navigation, save games

## Layout
`games/` your games · `library/` shared assets · `templates/` starting points · `docs/` manual · `src/`, `crates/ugeo/` the engine

Environment variables: `ULTRA_TEXTURES=1024` caps texture size on slow machines, `ULTRA_LOG=info` prints more, `ULTRA_MUTE=1` disables sound.
