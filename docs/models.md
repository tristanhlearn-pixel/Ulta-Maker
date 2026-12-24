# Models

`models/x.luau` returns `{ build = function(p) ... return geo end }`, or `{ file = "files/x.glb", scale = 1 }` for a model from another program: `.glb .gltf .fbx .obj`, with its materials, textures (inside the file, beside it or in `textures/`), bones and clips. Units and axes are converted. `model = "files/x.fbx"` uses one directly, and `world.modelInfo("files/x.fbx")` lists its clips, bones and size.

| Key | Meaning |
|---|---|
| `params` | defaults for `p`; each combination is built once and cached |
| `build(p)` | returns a Geo, a list of Geos, or named parts: `{ body = geo, turret = { geo = g, pos = vec3(0,1,0), children = { barrel = {...} } } }`. Parts can be moved at run time with `e:part("turret").rot = ...` |
| `masks = true` | bakes occlusion and edge wear for materials (`c.ao`, `c.edge`). Do this for props and characters; bevel first, since wear sits on the bevels |
| `lods` | automatic by default; `false`, or `{{ratio, distance}, ...}`. A table of params in place of the ratio rebuilds the model that way: `{{0.4, 20}, {{limbs = 8}, 60}}`. `lodScale` stretches the automatic distances |
| `cull`, `shadows`, `shape` | draw distance, shadow casting, default collider |
| `skeleton`, `clips` | see animation |

There are three ways to build shape. Mix them freely; `a + b` merges meshes.

## poly: hard-surface modelling
Select faces, then act on them. After `extrude` and `inset` the moved faces stay selected.
```lua run
local p = poly.box(2, 1, 1, { segs = vec3(4, 1, 1) })
p:select("top"):inset(0.08):extrude(-0.15)                       -- a recessed lid
p:select(function(f) return f.normal.x > 0.9 end):extrude(0.4, { scale = 0.6, steps = 2 })
p:select("all"):bevel(0.02, { segs = 2 })                        -- rounds every edge sharper than 30 degrees
local g = p:geo()                                                -- to a mesh; g:mat(...) etc.
assert(g.openEdges == 0)
```
`poly.box(w,h,d,{segs}) poly.cylinder(r,h,{top,sides,hsegs}) poly.grid(w,d,sx,sz) poly.faces(points, faces)`; `geo:poly()`.
`:select("all" "none" "invert" "top" "bottom" "sides", direction, tag, or function(face)) :pick({ 1, 4 })` (by number) where a face has `normal center area mat tag index selected`. `:grow(n) :extrude(dist,{individual,dir,scale,steps}) :inset(amount,{depth,individual}) :move :rotate :scale :delete :bridge() :cut(normal, d) :bevel(width,{segs,angle,border}) :crease(weight,{angle,border}) :subdivide(n) :mat(name) :tag(name) :geo(smoothAngle) :lattice(radius)`.
Smooth forms: model a coarse cage, `:crease()` the edges to keep, then `:subdivide(2)`.

Files that begin with `-- Made in the modelling view` were shaped by the user by hand, one step per line; `:pick({ 3, 7 })` chooses faces by number. Keep that form when you change them (one `b:...` line per step), so that they can open them there again. With the application open, `inspect` with `live: true` tells you which faces they have chosen.

## sdf: sculpting
Solid shapes that blend. Best for organic things, castings and melted joins.
```lua run
local body = sdf.ellipsoid(vec3(0.5, 0.35, 0.8))
local s = body:union(sdf.sphere(0.3):move(vec3(0, 0.3, -0.7)), 0.15)   -- last number is the blend radius
	:union(sdf.capsule(vec3(0.3, -0.2, -0.4), vec3(0.35, -0.7, -0.4), 0.12, 0.07):mirror("x"), 0.1)
	:subtract(sdf.box(0.2, 0.2, 2, { round = 0.05 }):move(vec3(0, 0.35, 0)), 0.03)
	:roughen({ amp = 0.01, scale = 0.1 })
local g = s:geo({ voxel = 0.03 })      -- or res = 64 cells on the longest side; sharp = 0..1 keeps edges crisp
assert(g.volume > 0)
```
`sphere(r) box(w,h,d,{round}) cylinder(r,h,round) capsule(a,b,ra,rb) torus(r,tube) cone(r,h,top) ellipsoid(v) plane(n,d) prism(sides,r,h) octahedron(r) gyroid(cell,thick) extrude(points,depth) revolve(points) tube(points, radius) mesh(geo) custom(fn,{min,max,cell}) union({...},blend)`.
`:move :rotate :scale :union :subtract :intersect :morph(o,t) :round(r) :shell(t) :elongate(v) :twist(deg) :bend(deg) :mirror("xz") :array(count, step) :radial(n) :warp(amp,scale) :roughen({amp,scale,octaves,seed,kind}) :color(c) :mat(name)`. Colours and materials blend along with the shapes.

## geo: meshes
`box(w,h,d,{bevel,bevelSegs,segs}) sphere(r) ico(r,levels) cylinder(r,h,{top,bevel,segs}) cone capsule torus plane(w,d,{segs}) lathe({{r,y},...}) extrude(points,depth,{holes,bevel}) tube(points, radius or fn(t),{sides,closed}) sweep(section, path,{scale,twist,closed}) loft(rings) hull(points) mesh({pos,idx}) spline(points,count) merge(list)`.
Edits change the mesh and return it: `:move :rotate :scale :recenter("bottom") :mat(name) :color(c or fn(pos,normal)) :twist(axis,deg) :bend(axis,toward,deg) :taper(axis,a,b) :warp(fn) :displace(fn) :roughen({amp,scale,ridged}) :subdivide(n) :subdivideTo(len) :relax(n) :mirror(axis) :array(n,step) :radial(n,axis) :solidify(t) :simplify(ratio) :smooth(angle) :flat() :flip() :masks() :bone(name) :cut(normal,d,capMaterial)`; copy with `:clone()`.
Exact booleans on closed meshes: `:union(o) :subtract(o) :intersect(o)`. Give a list to cut many holes at once, which is far faster than one by one.
Queries: `tris size min max center volume openEdges`, `:points(n)` for scattering, `:parts()`, `:fracture({pieces, inner, focus})`.
UVs are in metres, so textures keep one scale everywhere. `:uv("box" "planar" "cylinder" "sphere" "fit" "unwrap", {size})`.

```lua run
local wall = geo.box(4, 3, 0.3):subtract(geo.cylinder(0.8, 1):rotate(vec3(90, 0, 0)))
local rail = geo.tube(geo.spline({ vec3(0, 0, 0), vec3(1, 1, 0), vec3(3, 1, 1) }, 30), 0.05)
local vase = geo.lathe({ { 0, 0 }, { 0.3, 0 }, { 0.4, 0.4 }, { 0.15, 0.8 }, { 0.2, 1 } }, { smooth = 60 }):solidify(0.02)
assert(wall.openEdges == 0 and rail.tris > 0 and vase.tris > 0)
```

## Making it look good
Bevel everything: real edges catch light. Break up large flat areas with panels, seams, bolts and trims. Vary with `rng(p.seed)`. Give each surface type its own material slot. Check silhouettes with `look` from three sides, and `mode:"wireframe"` for density. Library examples worth copying: `droid`, `oak`, `pine`, `boulder`.
