-- Footstep.
return { range = 25, volume = 0.5, layers = { { wave = "pink", length = 0.12, decay = 0.05, volume = 0.5, lowpass = { 1600, 400 } }, { wave = "sine", freq = { 120, 60 }, length = 0.07, decay = 0.03, volume = 0.4 }, { wave = "crackle", freq = 700, length = 0.09, decay = 0.04, volume = 0.2, delay = 0.01, highpass = 1200 } } }
