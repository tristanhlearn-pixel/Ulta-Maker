return { range = 500, reverb = 0.5, room = 1, echo = { time = 0.24, feedback = 0.3, mix = 0.25 }, layers = {
	{ wave = "noise", length = 0.04, attack = 0, decay = 0.010, volume = 0.6, highpass = 900, lowpass = 5200, drive = 3 }, { wave = "noise", length = 0.4, attack = 0, decay = 0.09, volume = 0.9, lowpass = { 2600, 320 }, drive = 5 }, { wave = "sine", freq = { 130, 46 }, length = 0.2, decay = 0.07, volume = 0.8, drive = 2 },
} }
