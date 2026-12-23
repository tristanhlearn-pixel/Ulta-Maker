# Environment: sky, light and image

`env = {...}` in a scene, or `world.env({...})` at any time; only the keys given change. `world.getEnv()` returns what was set.

| Group | Keys (default) |
|---|---|
| Sky | `sky` = `"painted"`, `"atmosphere"` (physical, follows the sun) or a colour; `top horizon ground`, `clouds` 0..1, `cloudScale cloudColor cloudOffset`, `stars` |
| Custom sky | `skyCode` WGSL editing `c` from `dir`, `skyFunctions`, `skyUniforms`, `skySize` (512) |
| Sun | `sunElevation` (45) `sunAzimuth` (35; 0 is -Z, 90 is +X), `sun` intensity (1), `sunColor`, `sunSoftness` |
| Shadows | `shadows`, `shadowDistance` (150), `cascades` (4), `shadowSize` (2048), `contactShadows` |
| Ambient | `ambient` sky light (0.8), `ambientColor` + `ambientFlat` for interiors |
| Fog | `fog` density (0.01 is thick at 100 m), `fogColor`, `fogSun` glow; `volumetric` for light shafts |
| Exposure | `exposure` in stops, `autoExposure = true` or `{min, max, speed}` |
| Look | `tonemap` (`aces agx filmic tony reinhard neutral none`), `contrast saturation temperature tint lift gain grain vignette chroma distortion sharpen` |
| Effects | `bloom` (0.12) `bloomThreshold`, `ao aoRadius`, `reflections` (screen space), `dof = {focus, aperture}`, `motionBlur` |
| Edges | `aa` = `taa smaa fxaa msaa none` |

```lua run
world.env({ sunElevation = 8, sunAzimuth = 250, sunColor = "#ffb070", top = "#26345e", horizon = "#e08a5a", clouds = 0.55, cloudColor = "#e9b7a0", fog = 0.004, fogColor = "#c98a6a", exposure = 0.3 })
world.env({ sky = "#050608", sun = 0, ambient = 0.15, fog = 0.02, fogColor = "#0a0d12" })       -- interior or night
world.env({ sky = "painted", sun = 1, skyUniforms = { band = "#48ffb0" }, skyCode = [[ c += band * pow(sat(1.0 - abs(dir.y - 0.35 - noise2(dir.xz * 3.0) * 0.15) * 6.0), 2.0) * 0.4; ]] })
```
Mood comes mostly from sun angle, fog colour and contrast between warm key light and cool shadow. Interiors: turn `sun` and `ambient` down, light with spawned lights, and give visible fixtures a glowing material. Ready-made moods: `env = { preset = "dusk" }`, one of `day morning dusk overcast night storm interior space`; other keys override it.
Changing `painted` sky values rebuilds the sky (tens of milliseconds); for a continuous day cycle use `"atmosphere"` and move `sunElevation`.

## Bounced light and reflections
`world.bakeLight{...}` traces light through everything that stays put and stores what bounces, so interiors look real: a red wall tints the floor, corners darken, puddles mirror the room. Call it last in `build`. It takes seconds the first time, then loads from `baked/` until the level changes.
```lua file=scenes/baked_doc.luau
return { env = { sunElevation = 35, sunAzimuth = 80, exposure = 1.5 }, build = function(world)
	world.spawn({ name = "floor", model = geo.box(6, 0.2, 6), material = "#9a8f80 rough=0.6", body = "static" })
	world.spawn({ name = "wall", model = geo.box(0.2, 3, 6), pos = vec3(-3, 1.5, 0), material = "#a03a2a rough=0.8", body = "static" })
	world.spawn({ name = "roof", model = geo.box(6, 0.2, 6), pos = vec3(0, 3, 0), material = "#b5b0a6 rough=0.9", body = "static" })
	world.bakeLight({ samples = 64, volumes = { { center = vec3(0, 1.5, 0), size = vec3(6, 3, 6), cell = 1 } }, probes = { { center = vec3(0, 1.5, 0), size = vec3(6, 3, 6) } } })
	world.fogBox({ center = vec3(0, 1.5, 0), size = vec3(6, 3, 6), density = 0.03 })
end }
```
- `volumes` hold soft light on a grid: one per room, `cell` 0.5 indoors to 2 outdoors. `probes` hold reflections: one per room, sized to its walls. Also `samples` (512), `bounces` (3), `probeSize` (64), `boost`.
- Static, kinematic-free entities without a skeleton count. Give anything that will move or vanish `movable = true` on spawn. Lights spawned later are not in the bake.
- Interiors are dark next to daylight. Raise `exposure` until the room reads and let windows burn out, as a camera would.
- `world.fogBox{center, size, density, color}` fills a box with haze that shows sun shafts. Lamps join in with `light = { ..., shafts = true }`.
