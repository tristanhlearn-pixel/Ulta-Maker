# Physics

`body` on spawn or `e:body(...)`: a type name or a table.

`type`: `static` never moves; `dynamic` falls and collides; `kinematic` is moved by code and pushes others; `character` walks; `sensor` only detects.
`shape`: by default static bodies use the model's mesh and moving ones a hull per loose piece. Or `"box" "sphere" "capsule" "cylinder" "trunk" "hull" "hulls" "mesh"` fitted to the model, or sizes: `{box = vec3(1,2,1), at = vec3(0,1,0)}`, `{type = "capsule", radius = 0.35, height = 1.8, at = vec3(0,0.9,0)}`.
Also `mass friction bounce gravity damping spinDamping centerOfMass ccd` (fast objects), `lock = "rot"` or `"x rz"`, `layer = "enemy"`, `mask = {"default", "player"}`.

```lua run
local b = world.spawn({ name = "ball", model = geo.sphere(0.3), pos = vec3(0, 5, 0), body = { type = "dynamic", shape = "sphere", mass = 2, bounce = 0.6 } })
b.vel = vec3(0, 0, -3)
b:impulse(vec3(0, 4, 0))                      -- kg·m/s, optional world point
local zone = world.spawn({ name = "zone", pos = vec3(0, 1, -8), body = { type = "sensor", shape = { box = vec3(4, 2, 4) } }, onTrigger = function(e, other) end })
local hit = world.ray(vec3(0, 10, 0), vec3(0, -1, 0), 50, { ignore = b, radius = 0.1 })   -- {entity, pos, normal, dist} or nil
local near = world.overlap(vec3(0, 1, 0), 3)
```
Bodies become solid at the next physics step, so rays do not see something spawned in the same frame.
`onHit(other, speed)` and `onTrigger(other)` run on both entities.

## Characters
`body = "character"` with `e:walk(velocity, {jump, gravity, step, slope, fly})` once per frame. It handles gravity, slopes up to `slope` degrees, steps up to `step` metres and sliding, and returns `grounded, groundNormal, verticalSpeed`. `jump` is an upward speed; pass it only on the frame of the jump. Default gravity is 19.6 (snappy); `world.gravity(9.81)` changes it.

## Joints
`world.joint({type, a, b, anchorA, anchorB, axis, min, max, motor, force, swing})`; types `fixed hinge ball slider rope`. Anchors are local to each body. `motor` is degrees per second on a hinge.
```lua run
local post = world.spawn({ name = "post", model = geo.box(0.1, 2, 0.1), pos = vec3(5, 1, 0), body = "static" })
local door = world.spawn({ name = "door", model = geo.box(1, 2, 0.08), pos = vec3(5.6, 1, 0), body = { type = "dynamic", shape = "box", mass = 20 } })
world.joint({ type = "hinge", a = post, b = door, anchorB = vec3(-0.6, 0, 0), axis = vec3(0, 1, 0), min = -100, max = 100 })
```

## Vehicles
`world.vehicle(e, {...})` gives a dynamic body sprung wheels. An axle makes a wheel on each side of the car. Ready to drive: `world.spawn("buggy", { pos = ... })`.
```lua run
local car = world.spawn({ name = "truck", model = geo.box(1.6, 0.6, 3.6), pos = vec3(20, 1.2, 0), body = { type = "dynamic", shape = { box = vec3(1.6, 0.6, 3.6) }, mass = 1200, centerOfMass = vec3(0, -0.3, 0) } })
local v = world.vehicle(car, { wheel = "wheel", power = 9, topSpeed = 40, axles = {
	{ pos = vec3(0.85, -0.35, -1.2), radius = 0.38, steer = 32 },                         -- the middle of the right wheel; -Z is forward
	{ pos = vec3(0.85, -0.35, 1.2), radius = 0.38, drive = true, handbrake = true },
} })
v:drive({ throttle = 1, steer = 0.2, brake = 0, handbrake = false })                      -- stays until the next call; negative throttle brakes, then reverses
local fast, sliding = v.speed, v.slip                                                     -- m/s; how fast the worst tyre slides, for smoke and squeal
```
Also `travel` (0.3 m of spring), `stiffness damping` (1), `grip` (1.15), `brakes` (11), `downforce` (1). `power` is acceleration in m/s². `wheel` names a model whose axle lies along X; or an axle has `parts = { "wheelR", "wheelL" }`, named children of the car. `v.wheels[i]` has `grounded slip squeeze`. Keep `centerOfMass` low.

## Water
`world.water{...}` makes a sea, or a lake with `size`. Waves are the same for eyes and physics: dynamic bodies float or sink by their weight and volume, and drift with `flow`.
```lua run
world.water({ level = 0, waves = 0.6, length = 16, direction = 30 })                      -- height and length of the swell in metres, where it goes
local crate = world.spawn({ name = "crate", model = geo.box(1, 1, 1), pos = vec3(0, 2, -40), body = { type = "dynamic", mass = 300 } })
crate:float(0.4)                                                                          -- or say how heavy it is compared to water
local deep = world.waterDepth(vec3(0, -3, -40))                                           -- metres below the surface; negative above, nil where there is none
```
Also `size` (metres, or `vec3(w, d, 0)`), `center`, `choppy` (0.8), `flow`, `material` (`"ocean"`, or `"water"`, `"water_stylized"`), `set` for its uniforms (`shallow deep foam clarity ripples`). Below the surface the view turns to `post/underwater` by itself.

## Ropes and cloth
```lua run
local mast = world.spawn({ name = "mast", model = geo.cylinder(0.05, 4), pos = vec3(0, 2, 10), body = "static" })
local bucket = world.spawn({ name = "bucket", model = geo.sphere(0.2), pos = vec3(1, 2, 10), body = { type = "dynamic", mass = 4 } })
world.rope({ from = mast, fromAt = vec3(0, 1.9, 0), to = bucket, length = 2.5 })          -- between two entities it also holds them together
world.rope({ from = vec3(-3, 3, 10), to = vec3(3, 3, 10), length = 7, radius = 0.03, material = "#30343a rough=0.6" })
local flag = world.cloth({ size = vec3(2, 1.2, 0), pos = vec3(1.05, 3.9, 10), pin = "left", wind = vec3(6, 0, 1), material = { color = "#c8352a", side = "double" } })
flag:wind(vec3(12, 0, 0))
```
`rope`: `from`, `to` (points or entities; without `to` it hangs loose), `length radius segments material wind`. `cloth`: `size cell pos rot`, `pin` = `"top" "corners" "left" "none"` or a list of `{ u, v }`, `to` (the entity that holds the pins), `material wind stiffness`. Both rest on colliders, and have `:point(u, v)`, `:wind(v)` and `:release(n)` (all pins, or the nth). Capes and banners: `to = e:bone("chest")`.
