-- A short blip built from layers. Play it with world.sound("<name>", { pos = ... }).
return {
	range = 30,
	layers = {
		{ wave = "sine", freq = { 420, 880 }, length = 0.18, decay = 0.09, volume = 0.5 },
		{ wave = "noise", length = 0.05, decay = 0.02, volume = 0.2, lowpass = { 6000, 1500 } },
	},
}
