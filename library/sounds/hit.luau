-- Hit confirmation.
return { range = 40, layers = { { wave = "sine", freq = { 620, 240 }, length = 0.1, decay = 0.04, volume = 0.5, drive = 0.3 }, { wave = "noise", length = 0.07, decay = 0.025, volume = 0.5, lowpass = { 5000, 1200 } } } }
