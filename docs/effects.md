# Effects

Particles simulated on the GPU, ribbons, and full-screen effects.

## Particles
`fx/x.luau` returns one layer, or `{ layers = {...}, light = {color, intensity, range, fade}, shake = 0.5, sound = "name" }`. Play with `world.fx("x", {pos, rot, dir, scale, parent, uniforms})`, which returns a handle: `:stop() :destroy() :move(p) :rate(k) :attract(p)`.

| Key | Meaning |
|---|---|
| `rate`, `burst`, `duration`, `loop`, `delay`, `max` | births per second; count or `{{time, count}}`. A `rate` without `duration` runs until stopped |
| `life speed size spin` | number or `{min, max}` |
| `shape` | `{type="point" "sphere" "disc" "cone" "ring" "box" "line", radius, size, thickness, length, surface}`; particles leave along up (+Y) or outward |
| `spread`, `gravity`, `drag`, `inherit` | cone half-angle; pull down or a vector; air resistance; share of the emitter's velocity |
| `turbulence`, `attract`, `collide`, `bounce` | `{strength, scale, speed}`; `{to, strength}`; bounce off visible surfaces |
| `shelter` | `true`: within 16 m of the camera nothing passes through what stands on top, so rain stays off indoor floors. Code can ask `roof_at(p.pos)` for the height there |
| `color`, `alpha`, `scale` | over life: one value, `{a, b, c}` or `{{time, value}}` |
| `sprite` | `soft disc ring spark smoke flame star none`; or `texture` with `sheet = {cols, rows, cycles, randomStart}` |
| `blend`, `glow`, `lit`, `soft` | `alpha add multiply premultiplied`; brightness; shaded by lights (smoke); fade near surfaces in metres |
| `orient`, `stretch` | `camera velocity upright ground`; length by speed |
| `mesh` | a model or Geo per particle: debris, leaves, coins |
| `space` | `world` or `local` |
| `uniforms init update look functions` | WGSL |

`init` and `update` edit `p`: `pos vel life age size rot spin color custom`; they read `t` (0..1), `dt`, `time`, `E.world[3].xyz` (emitter position), `rand()`, `rand_dir()` and all noise functions. `look` edits `color` (rgba), `emissive`, `normal`; it reads `uv`, `q` (-1..1), `t`, `seed`, `custom`.

```lua file=fx/sparks_doc.luau
return {
	layers = {
		{ burst = 40, life = { 0.3, 0.8 }, speed = { 3, 9 }, spread = 50, gravity = 12, size = { 0.02, 0.05 }, sprite = "spark", stretch = 0.04, blend = "add", glow = 6, color = { "#fff3c4", "#ff7a1c" }, collide = true },
		{ burst = 6, life = { 0.5, 1 }, speed = { 0.4, 1 }, size = { 0.2, 0.4 }, scale = { 0.5, 1.6 }, sprite = "smoke", color = "#8a8580", alpha = { 0.4, 0 } },
	},
	light = { color = "#ffb060", intensity = 4, range = 6, fade = 0.15 },
}
```
```lua file=fx/orbit_doc.luau
return { rate = 120, life = 2, size = 0.06, blend = "add", glow = 4, color = "#7fd8ff",
	init = [[ p.custom = vec4<f32>(rand() * TAU, 0.6 + rand() * 0.6, 0.0, 0.0); ]],
	update = [[ let a = p.custom.x + time * 2.0; p.pos = E.world[3].xyz + vec3<f32>(cos(a) * p.custom.y, t * 1.5, sin(a) * p.custom.y); ]] }
```
```lua run
local h = world.fx("sparks_doc", { pos = vec3(0, 1, 0), dir = vec3(0, 0, 1) })
local o = world.fx("orbit_doc", { pos = vec3(2, 0, 0) })
o:stop()
world.fx("explosion", { pos = vec3(0, 0, -20), scale = 1.5 })
```
Convincing effects layer a flash, a body, sparks, lingering smoke and a light. Judge them with `look` asset `fx/x`: a strip of `frames` over `seconds` that closes in on the effect by itself and says how large the view is (`distance` fixes it, to compare sizes). See the `library` page for ready-made ones (fire, smoke, explosions, lightning, magic, weather, splashes...); most take `uniforms` such as colours.

## Game feel
`world.feel("hit_heavy", { at, entity, dir, power, text })` makes one moment land: camera shake and kick, a frozen instant, a flash and squash of the thing, a wash over the screen, controller rumble, sound, particles, a number. `power` (1) scales all of it, and distance weakens it. Use it for every action the player should notice.
Library: `hit_light hit_heavy hurt kill explode shoot land jump pickup level_up deny`. Your own in `feel/`, from scratch or with `base`:
```lua file=feel/anvil_doc.luau
return {
	shake = { size = 0.3, push = true }, stop = 0.06,                          -- push: along `dir`; stop: seconds the world stands still
	slow = { scale = 0.4, time = 0.2 }, flash = { color = "#ffd080", glow = 2, time = 0.1 }, squash = 0.2,
	kick = { fov = -4, pitch = 1, back = 0.05, time = 0.25 }, screen = { color = "#ffffff", alpha = 0.2, time = 0.2 },
	rumble = { strong = 0.6, weak = 0.3, time = 0.15 }, sound = "hit", fx = "sparks", reach = 30,
}
```
```lua run
local e = world.spawn({ name = "pot", model = geo.box(1, 1, 1), pos = vec3(0, 0.5, 0), material = "#a06040" })
world.feel("anvil_doc", { entity = e, dir = vec3(1, 0, 0), power = 1.2, text = "-25" })
world.popup("+1", vec3(0, 2, 0), { color = "#ffe080", size = 30 })         -- words in the world: damage, "+1", "Locked"
```
Players can turn shaking down in the settings, which weakens all of this.

## Ribbons
`world.trail(entity, {width, endWidth, life, color, material, offset, normal})`: tracers, sword arcs, tyre marks (`normal = vec3(0,1,0)`). It ends by itself when the entity is destroyed.

## Decals
`world.decal{texture, pos, normal, size, depth, rotate, parent, life}` projects a texture onto whatever is there: bullet holes, stains, posters, road markings. Its alpha is the shape and its normal map dents the surface.
```lua run
world.texture("hole_doc", { size = 128, clamp = true, relief = 0.1, code = [[ let r = length(uv * 2.0 - 1.0); s.albedo = vec3<f32>(0.03); s.alpha = smoothstep(0.9, 0.6, r); s.height = smoothstep(0.2, 0.9, r); ]] })
world.decal({ texture = "hole_doc", pos = vec3(0, 1, -2), normal = vec3(0, 0, 1), size = vec2(0.2), life = 20 })
```

## Destruction
`world.shatter(entity, {pieces, at, power, inner, life})` replaces an entity with physical chunks cut from its own shape. `world.explode(pos, radius, power)` pushes bodies and calls `onExplosion`.

## Screen effects
```lua run
local wall = world.spawn({ name = "any name", model = geo.box(2, 2, 0.2), material = "#c0b8a8", pos = vec3(0, 1, 0) })
assert(#world.shatter(wall, { pieces = 8, at = vec3(0, 1, 0.1), power = 3 }) >= 4)
world.post("scan", { stage = "final", uniforms = { amount = 0.2 }, code = [[ color *= 1.0 - amount * (0.5 + 0.5 * sin(px.y * 1.5)); ]] })
world.postSet("scan", "amount", 0.05)
world.post("scan", nil)
```
Code edits `color`; it reads `uv px size texel time`, `scene(uv)`, `depth_at(uv)` in metres, `world_at(uv)`, `normal_at(uv)`, `project(worldPos)`. `stage = "light"` runs before tone mapping and also knows `sun_dir` and `sun_light`. For costly things such as fog or clouds, `scale = 0.5` draws on a picture of half the size that is laid over the image afterwards: such code starts with nothing and sets `color` (already multiplied by its cover) and `alpha`. `order` sorts several. Files in `post/` load by name: `world.post("noir")`. The library has `clouds ink sketch halftone noir vhs crt pixel night_vision thermal sonar underwater heat damage speed glitch`. Preview with `look` asset `post/ink`.
