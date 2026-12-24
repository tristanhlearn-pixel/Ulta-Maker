-- A clap of thunder that rolls away.
return { range = 4000, layers = {
	{ wave = "crackle", freq = { 220, 30 }, length = 0.7, attack = 0.002, decay = 0.35, volume = 0.6, lowpass = { 7000, 1200 }, drive = 0.6 },
	{ wave = "noise", length = 1.4, attack = 0.01, decay = 0.6, volume = 0.8, lowpass = { 1800, 120 }, drive = 0.7 },
	{ wave = "pink", length = 7, attack = 0.2, decay = 3.2, volume = { { 0, 0.6 }, { 0.12, 1 }, { 0.22, 0.45 }, { 0.34, 0.9 }, { 0.5, 0.35 }, { 0.62, 0.6 }, { 1, 0 } }, lowpass = { 420, 60 }, drive = 0.5 },
}, reverb = 0.5, room = 1 }
