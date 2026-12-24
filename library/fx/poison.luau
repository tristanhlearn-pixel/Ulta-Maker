-- A lingering cloud of toxic gas with bubbles popping in it.
return { layers = {
	{ rate = 14, life = { 2.5, 4 }, shape = { type = "disc", radius = 1.3 }, speed = { 0.05, 0.3 }, size = { 1, 1.7 }, scale = { 0.6, 1.4 }, spin = { -15, 15 }, sprite = "smoke", lit = true, color = { "#8fbf2a", "#4d7a1c" }, alpha = { { 0, 0 }, { 0.3, 0.42 }, { 1, 0 } }, turbulence = { strength = 0.5, scale = 1.4 }, soft = 0.8 },
	{ rate = 9, life = { 0.8, 1.5 }, shape = { type = "disc", radius = 1.2 }, speed = { 0.3, 0.8 }, size = { 0.04, 0.12 }, sprite = "none", blend = "add", glow = 1.2, color = "#c8ff5a", look = [[ let r = length(q); color.a *= smoothstep(0.95, 0.85, r) * (0.18 + smoothstep(0.6, 0.9, r) * 0.7 + smoothstep(0.3, 0.05, length(q - vec2<f32>(-0.35, 0.35)))) * step(t, 0.94); ]] },
}, light = { color = "#a8e03a", intensity = 0.7, range = 5 } }
