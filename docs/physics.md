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
