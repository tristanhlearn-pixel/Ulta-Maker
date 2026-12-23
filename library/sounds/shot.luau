-- Rifle shot: crack, body thump, mechanical tick and a room tail.
return { range = 140, layers = {
	{ wave = "noise", length = 0.09, attack = 0.0005, decay = 0.05, volume = 0.95, lowpass = { 14000, 2500 }, drive = 0.5 },
	{ wave = "sine", freq = { 190, 42 }, length = 0.18, decay = 0.09, volume = 0.9, drive = 0.35 },
	{ wave = "pink", length = 0.55, decay = 0.22, volume = 0.38, lowpass = { 3800, 350 } },
	{ wave = "square", freq = 2300, length = 0.015, volume = 0.1, delay = 0.055, highpass = 1500 },
}, reverb = 0.22, room = 0.5 }
