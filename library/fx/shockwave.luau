-- A ring racing outward along the ground with dust behind it: landings, slams, blasts.
return { layers = {
	{ burst = 1, life = 0.45, size = 10, orient = "ground", sprite = "ring", blend = "add", glow = 2, color = "#dfeeff", scale = { { 0, 0.05 }, { 0.4, 0.7 }, { 1, 1 } }, alpha = { 0.9, 0 }, soft = 0 },
	{ burst = 60, life = { 0.5, 1.1 }, shape = { type = "ring", radius = 0.5 }, speed = { 5, 9 }, drag = 3.5, size = { 0.5, 0.9 }, scale = { 0.4, 1.8 }, sprite = "smoke", color = "#a89c8c", alpha = { { 0, 0.5 }, { 1, 0 } }, update = [[ p.vel.y *= 0.8; ]] },
}, shake = 0.35 }
