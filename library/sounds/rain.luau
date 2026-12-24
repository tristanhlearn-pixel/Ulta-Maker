-- Looping rain on hard ground.
return { loop = true, volume = 0.4, layers = {
	{ wave = "pink", length = 6, attack = 0.4, release = 0.4, volume = { { 0, 0.5 }, { 0.4, 0.6 }, { 0.7, 0.48 }, { 1, 0.5 } }, highpass = 700, lowpass = 7500 },
	{ wave = "crackle", freq = { 160, 160 }, length = 6, attack = 0.4, release = 0.4, volume = 0.35, highpass = 1500, lowpass = 6500 },
	{ wave = "noise", length = 6, attack = 0.4, release = 0.4, volume = 0.05, lowpass = 300 },
} }
