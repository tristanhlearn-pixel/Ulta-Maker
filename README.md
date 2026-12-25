# Ultra Maker

A native 3D game engine in Rust, built to be driven by AI agents. You describe the game; Claude or Codex writes it, looks at renders of it, plays it, and fixes what is wrong.

Models, textures, materials, animation, particles, sound and gameplay are all plain text (Luau and WGSL), so an agent can make or change anything, and every game hot-reloads.

## The application
Open Ultra Maker and you get a start page with your games. Open one to edit it:

- **Scene**: click things, move them with handles, change their values, drop in models, materials and effects from the asset browser, change sun, sky and lens. Undo, redo and save.
- **Modelling**: *+ Add > Shape by hand* opens a modelling view: click faces, then extrude, inset, round, cut, move, turn, scale or paint them. Every step stays editable, and is saved as readable code that an AI can carry on from.
- **Files**: every model, material, texture and effect is a short text file. Open one and a picture of the result sits beside it, with sliders for its values.
- **Logic**: watch behaviour as it runs. States are boxes, the present one lights up, and every decision has its reason beside it ("chase, because: sees the player").
- **Free assets**: find models, surfaces and skies from Poly Haven by plain words and put them into the game with a click. All are free for any use.
- **Assistant**: talk to Claude or Codex inside the window. It knows what is open and what you have selected.
- **Play** runs the game right there. Pause it, change speeds, colours or places while it runs, and on Stop choose what to keep. A change to one crate can be given to every crate, and what you moved by hand stays moved when an AI rewrites the scene. **Export** turns it into one `.exe` for Windows, one application for Mac and one file for Linux, whichever computer you are on. Players need nothing else.

Four sample games come with it: `blacksite` (body-cam shooter), `longshadow` (open world), `neon` (top-down waves) and `sandbox`.

### Getting it
Every push builds ready-to-run downloads: open the latest green run under **Actions**, and take `Ultra-Maker-Windows`, `Ultra-Maker-Mac` or `Ultra-Maker-Linux` at the bottom (you need to be signed in to GitHub).

The programs are not signed with a paid certificate, so the first start asks for confirmation. Windows: *More info*, then *Run anyway*. Mac: open it once, then *System Settings > Privacy & Security > Open Anyway*. The same goes for games you export.

### Building it yourself
1. Install [Rust](https://rustup.rs). On Linux also: `sudo apt install g++ pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`
2. `cargo build --release` (the first build takes several minutes), then `./ultra` (on Windows `.\ultra`)

A GPU with Vulkan, Metal or DirectX 12 is needed for real-time speed.

## Plug in any AI
Press **Connect an AI** on the start page and choose Claude Code, Claude Desktop, Codex, Cursor, VS Code, Windsurf or Gemini CLI. That adds the engine to the program's own list of tools (MCP); your other settings stay, and a copy of the old file is kept. From a terminal: `./ultra connect`, or `./ultra connect codex`. For anything else, *Copy settings for another program* gives you the lines to paste.

After that the AI needs nothing but this connection: no open window, no particular folder, no access to your files. Through seven tools it reads the manual, writes and edits files, sees pictures of every asset and scene, plays the game with simulated input and checks the result, measures performance, and can take back any change, as every state of a game is kept. It is told what no picture shows well: what floats or overlaps and by how much, how bright a picture is, what every character is doing and why, and what a game still lacks before it is finished.

It also works without connecting: run `claude` or `codex` in the Ultra Maker folder and approve the `ultra` server when asked. In a copy of this repository on Windows, first change the command in `.mcp.json` to `"cmd"` with `"args": ["/c", "ultra.cmd", "mcp"]`, and the same in `.codex/config.toml`.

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
| `./ultra connect [program]` | give an AI program the engine's tools |
| `./ultra docs [page]` | the manual; `docs library` lists everything ready to use |

## What is in the box
- **Modelling**: polygon tools, sculpting with signed distance fields, watertight booleans, bevels, automatic LODs, fracture, automatic skinning; import of FBX, OBJ and glTF with bones, clips and textures
- **Surfaces**: GPU-generated PBR textures, custom shader code for surface, vertex and lighting, decals
- **Library**: over a hundred ready-made materials, effects, screen filters, textures and sounds, each adjustable without copying: force fields, holograms, lava, glass, car paint, fire, lightning, ink outlines, night vision...
- **Light**: live global illumination and reflections without baking (open a door and the room lights up), or baked by a built-in path tracer; light shafts; physical, painted or photographed (HDRI) skies
- **Weather**: clouds with depth that you can fly through, rain that stays off indoor floors, puddles, settling snow, storms with lightning, all from one line
- **Worlds**: endless or eroded terrain streamed around the player, tens of thousands of scattered plants and rocks
- **Motion**: skeletal animation with layers, masks and IK, ragdolls, state machines, GPU particles, destruction
- **Physics**: vehicles, water with waves that things float in, ropes, cloth, characters, joints
- **Cameras**: follow one or many with dead zones, look-ahead and limits, ride rails, dodge walls, glide from one to the next, breathe like a hand-held one
- **Game feel**: one call gives a hit its shake, freeze, flash, squash, sound, sparks and rumble
- **Behaviour**: brains made of states, rules and senses (sight, hearing, memory) that record why they do what they do
- **Story**: conversations with choices, quests, subtitles, translations, all plain text
- **For players, in every game without asking**: keys that can be changed, five save slots with a backup of each, settings for sound, picture, shaking and subtitles, and a loading screen that prepares models, effects and shaders, so that games do not stutter the first time something appears
- **Cutscenes**: camera moves, actors, subtitles, sound and events on one timeline
- **Multiplayer**: host and join over UDP, shared entities that move smoothly for everyone, and tests that run several players at once
- **The rest**: synthesised or recorded sound, music, interface, navigation

## Layout
`games/` your games · `library/` shared assets · `templates/` starting points · `docs/` manual · `src/`, `crates/ugeo/` the engine

Environment variables: `ULTRA_TEXTURES=1024` caps texture size on slow machines, `ULTRA_LOG=info` prints more, `ULTRA_MUTE=1` disables sound.
