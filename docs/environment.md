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
Mood comes mostly from sun angle, fog colour and contrast between warm key light and cool shadow. Interiors: turn `sun` and `ambient` down, light with spawned lights, and give visible fixtures a glowing material. Changing `painted` sky values rebuilds the sky (tens of milliseconds); for a continuous day cycle use `"atmosphere"` and move `sunElevation`.
