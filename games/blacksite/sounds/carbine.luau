-- 5.56 from behind the gun: supersonic crack, chest thump, ringing body, long outdoor tail.
return { range = 400, reverb = 0.28, room = 0.9, echo = { time = 0.19, feedback = 0.22, mix = 0.16 }, layers = {
	{ wave = "noise", length = 0.05, attack = 0, decay = 0.011, volume = 1.0, highpass = 1400, drive = 5 },
	{ wave = "noise", length = 0.20, attack = 0, decay = 0.050, volume = 0.95, lowpass = { 7500, 700 }, drive = 7 },
	{ wave = "sine", freq = { 190, 44 }, length = 0.18, attack = 0, decay = 0.060, volume = 1.0, drive = 4 },
	{ wave = "noise", length = 0.9, attack = 0.004, decay = 0.26, volume = 0.26, lowpass = { 2600, 240 } },
} }
