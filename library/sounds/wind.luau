-- Looping wind.
return { loop = true, volume = 0.35, layers = { { wave = "pink", length = 9, attack = 0.5, release = 0.5, volume = { { 0, 0.35 }, { 0.3, 0.7 }, { 0.55, 0.3 }, { 0.8, 0.6 }, { 1, 0.35 } }, lowpass = { { 0, 420 }, { 0.3, 950 }, { 0.6, 380 }, { 0.85, 760 }, { 1, 420 } } } } }
