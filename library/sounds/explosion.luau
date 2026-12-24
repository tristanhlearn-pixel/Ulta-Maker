-- Large explosion with a long tail.
return { range = 260, layers = {
	{ wave = "noise", length = 0.25, attack = 0.001, decay = 0.1, volume = 0.9, lowpass = { 9000, 900 }, drive = 0.8 },
	{ wave = "sine", freq = { 95, 24 }, length = 1.1, decay = 0.6, volume = 1, drive = 0.5 },
	{ wave = "pink", length = 2.6, decay = 1.2, volume = 0.7, lowpass = { 2200, 90 }, drive = 0.3 },
	{ wave = "crackle", freq = { 90, 6 }, length = 2, decay = 1, volume = 0.5, delay = 0.1, highpass = 600 },
}, reverb = 0.3, room = 0.8 }
