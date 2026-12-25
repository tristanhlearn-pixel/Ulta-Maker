# Start here

A game is a folder of small Luau files. Every file returns a table; the engine finds it by folder and name.

```
games/mygame/
  game.luau            title, first scene, input actions
  scenes/main.luau     what is in the world
  prefabs/ scripts/    reusable entities and behaviours
  models/ materials/ textures/ anims/ animators/ fx/ feel/ sounds/ terrains/ post/ sequences/
  brains/ talks/ quests/ lang/       behaviour, conversations, quests, translations
  files/               png, jpg, glb, gltf, fbx, obj, wav, mp3, ogg
  lib/                 shared code, loaded with require("name")
library/               the same folders, shared by all games
```

An id is the path without extension: `models/props/barrel.luau` is `"props/barrel"`. A game's file wins over a library file with the same name, so a copy in the game changes it there. Often a variant is enough: `return { base = "lava", uniforms = { hot = "#7dff3a" } }`. **Read the `library` page before making a material, effect or filter: there are over a hundred ready to use.**

Units: metres, seconds, degrees, kilograms. Y is up, -Z is forward, X is right. Rotations are `vec3(pitch, yaw, roll)`; yaw 90 faces -X. Colours are `"#ff8800"`, a basic name, or linear `vec3(r, g, b)`.

## Work loop
1. Write files, with your own file tools or the `files` tool, which also builds, checks and shows what you wrote. Any tool call picks up changes and restarts the scene.
2. `look` at the asset alone, then in the scene. Fix what looks wrong. Pictures come with their measured brightness; `grid: true` and `names: true` write coordinates and names onto them.
3. Read the placement notes that come with every change to a scene (`inspect {placement: true}` for all of them): what floats, sinks, overlaps or flickers, and by how much. Pictures hide such mistakes. `floating = true` marks what belongs in the air.
4. `play` with scripted input and `expect` checks for behaviour; `{ goto: "door" }` walks the player there and says what is in the way if it cannot. `inspect {logic: true}` tells what everybody is doing and why.
5. `project review` before calling it done: it checks every asset, plays, names what is missing and returns pictures with a scorecard. Let somebody else fill that in, such as a fresh agent.

Free models, surfaces and skies: `project` action `find` with plain words, then `get` with an `id` (Poly Haven, CC0; needs the internet). Mix them with your own work so that everything keeps one style.

Every state of the game is kept by itself: `project history` lists them, `project restore` brings one back, whole or one file. So try bold changes.

If the user has the application open, pass `live: true` to `inspect`, `look` or `exec` to work in their window. `inspect` then starts with what they have selected and any changes they made by hand; write those into the files.

To test a whole game, write a small bot in Luau that plays by the player's rules and run it with `play`; `games/blacksite/lib/bot.luau` is an example.

Errors name the file and line. An unknown option is always an error that lists the valid ones, so guessing an option name is cheap.

## A whole small game
```lua file=game.luau
return { title = "Doc game", start = "main", input = { boost = { "Shift", "PadB" } } }
```
```lua file=scenes/main.luau
return {
	env = { sunElevation = 40, sunAzimuth = 60, clouds = 0.4 },
	build = function(world)
		world.spawn({ name = "ground", model = geo.plane(80, 80), material = "#6f7f58 rough=0.95", body = "static" })
		world.spawn("crate_doc", { name = "crate", pos = vec3(3, 2, -4), body = "dynamic" })
		local hero = world.spawn("hero_doc", { name = "player", pos = vec3(0, 0.1, 6) })
		world.camera.rig = world.rigs.third(hero, { distance = 5 })
	end,
}
```
```lua file=prefabs/hero_doc.luau
return { model = "droid", body = "character", tags = { "player" }, script = "hero_doc" }
```
```lua file=scripts/hero_doc.luau
return {
	params = { speed = 4.5 },
	update = function(self, dt)
		local e, cam = self.entity, world.camera
		local want = quat(vec3(0, cam.yaw or 0, 0)) * input.move()
		local speed = if input.down("boost") then self.speed * 1.7 else self.speed
		local grounded = e:walk(want * speed, { jump = if input.pressed("jump") and e.grounded then 7.5 else nil })
		e.grounded = grounded
		local m = want:length()
		if m > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, want:yaw(), 12, dt), 0) end
		e:blend(if not grounded then { jump = 1, idle = 0, run = 0 } else { idle = 1 - m, run = m, jump = 0 })
	end,
}
```
```lua file=models/crate_doc.luau
return { masks = true, build = function(p)
	local b = poly.box(1, 1, 1):select("all"):inset(0.1, { individual = true }):extrude(-0.04, { individual = true })
	return b:select("all"):bevel(0.012):geo():mat("#8a6238 rough=0.8")
end }
```

## Games to learn from
`games/blacksite` realistic first-person shooter: weapon handling, squad and enemy AI, baked interiors, body-cam look. `games/neon` top-down waves: many lights, wet streets, upgrades. `games/longshadow` open world: large terrain, day cycle, gliding, melee, animals.

## Giving it to people
`./ultra export mygame windows mac linux` makes one `.exe`, one Mac application and one Linux file that need nothing installed; the user can also press Export in the application. The picture `icon.png` in the game folder becomes the icon (one is taken from the first scene if it is missing), `title` and `version` in `game.luau` the name and version.

## Where to read next
`library` everything ready to use · `world` entities, scripts, time, events · `models` · `materials` · `textures` · `animation` · `effects` particles, game feel, trails, screen effects · `terrain` big worlds · `environment` sky, light, weather, image look · `physics` bodies, vehicles, water, ropes, cloth · `controls` input, cameras that frame and blend, cutscenes · `audio` · `ui` · `ai` navigation, behaviour with senses · `story` conversations, quests, languages · `multiplayer` · `performance`
