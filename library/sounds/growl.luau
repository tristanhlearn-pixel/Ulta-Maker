-- Creature growl.
return { range = 45, layers = { { wave = "saw", freq = { { 0, 210 }, { 0.3, 260 }, { 1, 110 } }, length = 0.55, attack = 0.02, decay = 0.4, volume = 0.5, vibrato = 0.6, vibratoRate = 9, lowpass = { 1800, 500 }, resonance = 2.2, drive = 0.3, fm = 0.12, fmRatio = 0.5 }, { wave = "pink", length = 0.5, decay = 0.25, volume = 0.3, lowpass = 1400 } } }
