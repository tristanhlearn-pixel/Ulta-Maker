-- Quick sparkle when something is collected. Colour is the uniform `tint`.
return { layers = {
	{ burst = 18, life = { 0.3, 0.6 }, speed = { 1.4, 3 }, spread = 180, drag = 3, size = { 0.03, 0.06 }, sprite = "star", blend = "add", glow = 5, uniforms = { tint = "#ffd45a" }, look = [[ color = vec4<f32>(tint, color.a * (1.0 - t)); ]] },
	{ burst = 1, life = 0.3, size = 1.1, sprite = "ring", blend = "add", glow = 3, uniforms = { tint = "#ffd45a" }, scale = { 0.2, 1 }, look = [[ color = vec4<f32>(tint, color.a * (1.0 - t)); ]] },
}, light = { color = "#ffd45a", intensity = 3, range = 4, fade = 0.3 } }
