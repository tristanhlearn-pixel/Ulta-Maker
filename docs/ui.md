# Interface

`world.ui.set("screen", element or list)` shows a screen and replaces the old one; `nil` removes it. `world.ui.update("screen", "id", {...})` changes one element and is cheap enough for every frame.

An element is a table. Any of `left right top bottom` places it freely; otherwise it flows inside its parent.
`text size color shadow textAlign` · `image` (texture name) · `value` 0..1 with `fill` makes a bar · `bg border borderColor radius` · `width height maxWidth padding margin gap` (pixels, `"50%"`, `"10vw"`, `"10vh"`) · `dir` `row`/`column`, `align`, `justify` (`start center end between`), `wrap clip` · `visible rotate id children` · `button = true` with `hover`.

```lua run
world.ui.set("hud", {
	{ id = "hp", left = 24, bottom = 24, width = 240, height = 16, bg = "#00000099", radius = 8, value = 1, fill = "#e2463c" },
	{ id = "msg", text = "", size = 28, top = "20%", width = "100%", textAlign = "center", shadow = true },
	{ left = "50%", top = "50%", width = 6, height = 6, margin = -3, radius = 3, bg = "#ffffffcc" },
})
world.ui.update("hud", "hp", { value = 0.4 })
world.ui.set("menu", { left = 0, top = 0, width = "100%", height = "100%", bg = "#0b0e14cc", align = "center", justify = "center", gap = 16, children = {
	{ text = "PAUSED", size = 48 },
	{ id = "resume", button = true, padding = 14, radius = 8, bg = "#2c5f8a", children = { { text = "Resume", size = 22 } } },
} })
world.on("ui", function(screen, id) if id == "resume" then world.ui.set("menu", nil) end end)
world.ui.set("menu", nil)
```
