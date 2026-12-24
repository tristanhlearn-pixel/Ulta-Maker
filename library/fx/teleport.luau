-- Appearing or vanishing: a column of light collapses into sparks.
return { layers = {
	{ burst = 1, life = 0.45, size = 3.4, orient = "upright", randomRotation = false, sprite = "none", blend = "add", glow = 5, color = "#9adfff", init = [[ p.pos.y += 1.2; ]], look = [[ let w = mix(0.34, 0.01, pow(t, 0.6)); color.a *= smoothstep(w, w * 0.2, abs(q.x)) * smoothstep(1.0, 0.7, abs(q.y)) * (1.0 - t * 0.5); emissive = vec3<f32>(1.0) * smoothstep(w * 0.5, 0.0, abs(q.x)) * color.a * 3.0; ]] },
	{ burst = 90, life = { 0.4, 1.1 }, shape = { type = "box", size = vec3(0.6, 1.8, 0.6) }, speed = { 0.2, 1.4 }, spread = 180, drag = 2, size = { 0.014, 0.04 }, sprite = "soft", blend = "add", glow = 6, color = { "#ffffff", "#58b8ff" }, init = [[ p.pos.y += 0.9; ]], alpha = { 1, 0 } },
	{ burst = 1, life = 0.5, size = 3, orient = "ground", sprite = "ring", blend = "add", glow = 2, color = "#8fd4ff", scale = { 1, 0.1 }, alpha = { 0, 1 }, soft = 0 },
}, light = { color = "#8fd0ff", intensity = 9, range = 8, fade = 0.4 } }
