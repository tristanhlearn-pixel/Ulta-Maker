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
| Weather | `wet snow rain` on every surface, `overcast storm` for a dim sun and grey sky, all 0..1; better through `world.weather` |
| Effects | `bloom` (0.12) `bloomThreshold`, `ao aoRadius`, `reflections` (screen space), `dof = {focus, aperture}`, `motionBlur` |
| Edges | `aa` = `taa smaa fxaa msaa none` |

```lua run
world.env({ sunElevation = 8, sunAzimuth = 250, sunColor = "#ffb070", top = "#26345e", horizon = "#e08a5a", clouds = 0.55, cloudColor = "#e9b7a0", fog = 0.004, fogColor = "#c98a6a", exposure = 0.3 })
world.env({ sky = "#050608", sun = 0, ambient = 0.15, fog = 0.02, fogColor = "#0a0d12" })       -- interior or night
world.env({ sky = "painted", sun = 1, skyUniforms = { band = "#48ffb0" }, skyCode = [[ c += band * pow(sat(1.0 - abs(dir.y - 0.35 - noise2(dir.xz * 3.0) * 0.15) * 6.0), 2.0) * 0.4; ]] })
```
A photographed sky lights everything by itself: `env = { sky = "files/evening/evening.hdr" }`, an equirectangular `.hdr` such as `project` action `find` with kind `sky` fetches. The sun is put where the picture shows it, unless `sunElevation` or `sunAzimuth` is given; `skyTurn` (degrees) turns the picture, `skyBright` (1) sets its strength.
Mood comes mostly from sun angle, fog colour and contrast between warm key light and cool shadow. Interiors with walls and a roof are dark by themselves (see live light below): light them with spawned lights and visible fixtures of a glowing material. Ready-made moods: `env = { preset = "dusk" }`, one of `day morning dusk overcast night storm interior space`; other keys override it.
Changing `painted` sky values rebuilds the sky (tens of milliseconds); for a continuous day cycle use `"atmosphere"` and move `sunElevation`.

## Weather
```lua run
world.weather("rain")                                                  -- there at once when it is the first
world.weather({ rain = 1, cover = 0.95, storm = 1, lightning = 0.2, wind = vec3(6, 0, 2), over = 20 })   -- builds up over 20 s
```
`clear cloudy overcast fog drizzle rain storm snow blizzard` are ready; or give `rain snow cover storm fog lightning` (0..1) and `wind` in m/s yourself. One call changes everything together: clouds with depth, light, falling rain or snow, sound, thunder, and the ground. Surfaces get dark and shiny, puddles stand on level ground and ring where drops fall, snow settles in patches until it covers whatever faces up. It dries and melts again by itself. Exposure rises with the gloom, as an eye adapts. Rain does not fall through roofs that have a body, and with live light the floor below stays dry.

`world.weather()` returns the current values; `world.on("lightning", function(metres) end)` hears each flash. `sound = false` keeps it quiet, `clouds = false` leaves the sky alone. The ground alone: `world.env({ wet = 1, rain = 1 })`, `world.env({ snow = 0.7 })`. A material that should stay clean (a first-person weapon, a skin of water) has `weather = false`.

`world.post("clouds", { base = "clouds", uniforms = { cover = 0.5 } })` is only the clouds: lit by the sun, casting shadows on the land, and you can fly through them. They are the costliest thing in the sky, so on slow machines use the painted `clouds` instead.

## Live light
Light bounces everywhere, live and without baking: a red wall tints the floor, a room is dark until a door opens, a wall that falls lets the sun in within a second or two, and polished things mirror what is around them. It is on by default and covers 32 m around the camera in fine detail and 128 m in coarse. Rooms need closed walls of some thickness (0.2 m) and a roof.
- `gi = false` turns it off, `giCell` (1) is the distance between its points in metres: 0.5 for small rooms, 2 for wide land. `giBoost` (1) strengthens it.
- Glowing materials light their surroundings, so a lamp's shade or a screen needs no light of its own nearby.
- It is off at graphics quality 1, and where a scene has baked light.

## Baked light
Sharper and free at run time, but it stands still. `world.bakeLight{...}` traces light through everything that stays put and stores what bounces, so interiors look real: a red wall tints the floor, corners darken, puddles mirror the room. Call it last in `build`. It takes seconds the first time, then loads from `baked/` until the level changes.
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
