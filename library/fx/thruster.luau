-- Rocket or jet flame along -Y of the emitter: a hot core, shock diamonds and a blurred plume. Turn it with rot.
return { layers = {
	{ rate = 150, life = { 0.12, 0.2 }, shape = { type = "disc", radius = 0.06 }, size = { 0.26, 0.34 }, scale = { 1, 0.3 }, sprite = "soft", blend = "add", glow = 5, color = { "#ffffff", "#8fc4ff", "#3a63ff" }, inherit = 1, alpha = { 0.7, 0 }, init = [[ p.vel = -normalize(E.world[1].xyz) * (11.0 + rand() * 2.0); ]], look = [[ color.a *= 0.75 + 0.25 * sin(t * 36.0); ]] },
	{ rate = 60, life = { 0.25, 0.5 }, shape = { type = "disc", radius = 0.05 }, size = { 0.3, 0.45 }, scale = { 0.6, 2 }, sprite = "smoke", lit = false, blend = "add", glow = 1.2, color = { "#ffb060", "#a04a20" }, inherit = 0.6, alpha = { 0.3, 0 }, init = [[ p.vel = -normalize(E.world[1].xyz) * (7.0 + rand() * 3.0) + rand_dir() * 0.7; ]] },
}, light = { color = "#8fb8ff", intensity = 4, range = 8 } }
