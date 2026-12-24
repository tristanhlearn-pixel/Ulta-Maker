-- A firework bursting at the point. Colours are uniforms: a at the start, b at the end.
return { layers = {
	{ burst = 170, life = { 1.2, 2 }, speed = { 7, 8.5 }, spread = 180, drag = 1.3, gravity = 2.6, size = { 0.05, 0.09 }, sprite = "spark", stretch = 0.05, blend = "add", glow = 8, uniforms = { a = "#fff0b0", b = "#ff3d6e" }, look = [[ let k = smoothstep(0.05, 0.5, t); color = vec4<f32>(mix(a, b, k), color.a * (1.0 - pow(t, 3.0)) * (0.7 + 0.3 * step(0.4, fract(seed * 91.0 + time * 14.0)))); ]] },
	{ burst = 1, life = 0.14, size = 5, sprite = "star", blend = "add", glow = 6, color = "#fff4d8", alpha = { 1, 0 } },
}, light = { color = "#ffb0a0", intensity = 24, range = 40, fade = 0.5 } }
