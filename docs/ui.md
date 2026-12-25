# Interface

`world.ui.set("screen", element or list)` shows a screen and replaces the old one; `nil` removes it. `world.ui.update("screen", "id", {...})` changes one element and is cheap enough for every frame.

Sizes are pixels on a view 900 pixels high; everything scales with the window, so it looks the same on every screen.

An element is a table. Any of `left right top bottom` places it freely; otherwise it flows inside its parent.
`text size color shadow textAlign font` (`body bold title mono`, or a `.ttf` in the game's `fonts/`) · `image` (texture name) · `value` 0..1 with `fill` makes a bar · `bg border borderColor radius` · `width height maxWidth padding margin gap` (pixels, `"50%"`, `"10vw"`, `"10vh"`) · `dir` `row`/`column`, `align`, `justify` (`start center end between`), `wrap clip` · `visible rotate id children` · `button = true` with `hover`.

```lua run
world.ui.set("hud", {
	{ id = "hp", left = 24, bottom = 24, width = 240, height = 16, bg = "#00000099", radius = 8, value = 1, fill = "#e2463c" },
	{ id = "msg", text = "", size = 28, top = "20%", width = "100%", textAlign = "center", shadow = true },
	{ left = "50%", top = "50%", width = 6, height = 6, margin = -3, radius = 3, bg = "#ffffffcc" },
})
world.ui.update("hud", "hp", { value = 0.4 })
world.ui.set("shop", { left = 0, top = 0, width = "100%", height = "100%", bg = "#0b0e14cc", align = "center", justify = "center", gap = 16, children = {
	{ text = "UPGRADES", size = 60, font = "title" },
	{ id = "faster", button = true, padding = 14, radius = 8, bg = "#2c5f8a", children = { { text = "Run faster", size = 22 } } },
} })
world.on("ui", function(screen, id) if id == "faster" then world.ui.set("shop", nil) end end)
world.ui.set("shop", nil)
```

## The pause menu
Every game has one without any code: Escape or Start opens it, with Resume, Restart, Controls, Settings (volume, music, look speed, graphics quality, edge smoothing, screen shake, subtitles, language, full screen) and Quit. The game stands still meanwhile, the mouse is released, and settings are remembered. In `game.luau`:
```lua
return { title = "Doc game", start = "main",
	input = { dash = { "Q", "PadB" } },
	controls = { { "W A S D", "Move" }, { "Left click", "Fire" }, { "dash", "Dash" } },   -- fills the Controls page; always give this
	menu = { accent = "#ff3d9a",                                                          -- or menu = false to make your own
		save = function() return { pos = world.find("player").pos, story = world.story() } end,   -- adds Save and Load with five slots
		load = function(d) world.story(d.story) world.find("player").pos = d.pos end },
}
```
Players can change every key on the Controls page that is a key or an action (`dash`). `world.pause()` opens the menu from code; `world.settings` holds what the player chose (`volume music sensitivity invert quality smoothing shake subtitles language`).

## Subtitles
`world.say("Mira", "Behind you!")` or `world.say(nil, "[thunder]")` shows a line long enough to be read, in the size the player has chosen; it returns the seconds. Options: `time`, `sound` (the voice), `at`. Give one for every voice and every sound that matters to play. Conversations, quests and translations: see story.
