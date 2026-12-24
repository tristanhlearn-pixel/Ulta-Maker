-- Healing: green light rising around a character.
return { layers = {
	{ burst = 40, duration = 0.8, life = { 0.8, 1.5 }, shape = { type = "disc", radius = 0.6 }, speed = { 0.9, 2 }, size = { 0.03, 0.07 }, sprite = "soft", blend = "add", glow = 5, color = { "#e8ffd0", "#5dff8a" }, alpha = { { 0, 0 }, { 0.15, 1 }, { 1, 0 } } },
	{ burst = 9, life = { 0.8, 1.3 }, shape = { type = "disc", radius = 0.5 }, speed = { 0.7, 1.3 }, size = { 0.16, 0.26 }, randomRotation = false, sprite = "none", blend = "add", glow = 3, color = "#7dffa0", alpha = { { 0, 0 }, { 0.2, 1 }, { 1, 0 } }, look = [[ let a = abs(q); color.a *= max(step(a.x, 0.28) * step(a.y, 0.85), step(a.y, 0.28) * step(a.x, 0.85)); ]] },
	{ burst = 1, life = 0.7, size = 2.6, orient = "ground", sprite = "ring", blend = "add", glow = 1.6, color = "#7dffa0", scale = { 0.3, 1 }, alpha = { 0.8, 0 }, soft = 0 },
}, light = { color = "#6dff96", intensity = 3, range = 5, fade = 0.9 } }
