# Textures

`textures/x.luau` returns WGSL that runs on the GPU once and becomes tiling PBR maps with mipmaps.

`code` reads `uv` (0..1) and `px`, and sets `s.albedo s.alpha s.height s.rough s.metal s.ao s.emissive`. Normals come from `height` (0..1): `relief` is the depth of the relief divided by the texture's real width (0.02 = 2 cm deep on a 1 m tile).

| Key | Meaning |
|---|---|
| `size` | pixels, one number or `{w, h}` (1024) |
| `relief` (0.02), `clamp` | normal strength; `true` for cards that must not wrap |
| `code`, `functions`, `uniforms` | the program |
| `inputs = { photo = "files/a.png" }` | images readable as `photo(uv)` |
| `text = { sign = { text = "EXIT", res = {512, 128}, size = 0.7, align = 0.5 } }` | lettering, readable as `sign(uv).x`: signs, labels, stencils, screens |
| `albedo normal orm emissive height` | image files instead of code; ORM is occlusion, roughness, metal |

Use the `t...` noise functions with whole-number frequencies, or seams will show.
```lua file=textures/tiles_doc.luau
return { size = 512, relief = 0.015, code = [[
	let n = tfbm(uv, 8.0, 5);
	let b = bricks(uv, 4.0, 4.0, 0.05);             // xy inside the tile, z distance to the gap, w random per tile
	let face = smoothstep(0.0, 0.03, b.z);
	s.height = face * (0.8 + b.w * 0.1) + n * 0.05;
	s.albedo = mix(srgb(0.25, 0.24, 0.22), mix(srgb(0.45, 0.53, 0.55), srgb(0.6, 0.66, 0.66), b.w) + n * 0.04, face);
	s.rough = mix(0.95, 0.35 + n * 0.3, face); s.ao = mix(0.5, 1.0, face);
]] }
```
Good surfaces layer three scales: large tone changes, the pattern itself, and fine grain. Make crevices darker and rougher, and vary each brick, plank or stone by its random value. Preview with `look` asset `textures/x` (the maps), then `materials/x` (lit).

Library: `grass_ground dirt rock_cliff snow sand bark leaves pine_branch grass_blades`.
