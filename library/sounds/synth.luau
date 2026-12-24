-- Wide synth chord for music.
return { layers = { { wave = "saw", voices = 5, detune = 0.18, length = 0.5, attack = 0.01, decay = 0.35, sustain = 0.35, release = 0.18, volume = 0.3, lowpass = { 2600, 700 }, resonance = 1.2 }, { wave = "sine", freq = 220, length = 0.5, volume = 0.25, release = 0.15 } } }
