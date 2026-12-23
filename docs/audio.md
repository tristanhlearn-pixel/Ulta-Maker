# Audio

`sounds/x.luau` is a synthesiser patch, a `file = "files/x.ogg"`, or music. Play: `world.sound("x", {pos, parent, volume, pitch, vary, loop, fade})`; the result has `:stop(fade) :volume(v) :pitch(p)`. With `pos` or `parent` it is positional.

`layers` are summed: `wave` (`sine saw square triangle noise pink crackle`), `freq`, `length`, `attack decay sustain release`, `volume`, `delay`, `lowpass highpass resonance`, `drive crush`, `fm fmRatio`, `vibrato vibratoRate`, `voices detune duty`. `freq volume lowpass highpass fm` accept a number, `{from, to}` or `{{time 0..1, value}}`.
For the whole sound: `reverb room echo={time,feedback,mix} loop volume range`. `render = function(t) return sample end` with `length` computes samples in Luau.

```lua file=sounds/laser_doc.luau
return { range = 60, reverb = 0.15, layers = {
	{ wave = "saw", freq = { 1800, 180 }, length = 0.22, decay = 0.12, volume = 0.5, lowpass = { 7000, 900 } },
	{ wave = "noise", length = 0.05, decay = 0.02, volume = 0.4, highpass = 2000 },
} }
```
## Music
Notes are steps separated by spaces: `C4` starts one, `-` holds it, `.` is silence, `C4+E4+G4` a chord, `x` an untuned hit, `!` an accent. Tracks loop together; `repeat` a short pattern to match a longer one.
```lua file=sounds/tune_doc.luau
return { bpm = 96, tracks = {
	{ sound = "kick", notes = "x . . . x . . .", ["repeat"] = 2 },
	{ sound = "bass", notes = "A1 - - . A1 . C2 - F1 - - . G1 - - ." },
	{ sound = "synth", volume = 0.7, notes = "A3+C4+E4 - - - - - . . F3+A3+C4 - - - G3+B3+D4 - - ." },
} }
```
You cannot hear it, but `look` asset `sounds/x` shows the waveform and spectrogram: check length, attack, brightness and that it is not clipped or silent. Library: `shot explosion step hit reload pickup click growl wind`, instruments `synth bass kick snare hat`.
