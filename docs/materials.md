# Materials

`materials/x.luau` returns a table. Use it with `geo:mat("x")` or `material = "x"` on an entity. For a plain colour write it directly: `"#8a8d90 metal=1 rough=0.3"` (also `glow`, `alpha`, `clearcoat`, `transmission`).

| Key | Meaning (default) |
|---|---|
| `color`, `alpha`, `rough` (0.7), `metal` (0) | base look; with a texture they multiply it |
| `texture`, `size` | texture name or inline definition; metres per repeat (1) |
| `triplanar`, `untile`, `parallax` | project from three sides without UVs; 0..1 hides repetition; relief depth in metres |
| `normal`, `ao` | strengths (1) |
| `emissive`, `glow` | light given off; 1 is white on screen, 3+ blooms |
| `blend` | `opaque clip alpha add multiply premultiplied` |
| `side` | `front back double` |
| `wind` | sway, for plants and cloth |
| `clearcoat`, `clearcoatRough`, `reflectance`, `transmission`, `thickness`, `ior`, `absorb`, `absorbDistance`, `subsurface`, `anisotropy` | car paint, glass, skin, brushed metal |
| `unlit`, `fog`, `depthBias` | special cases |
| `uniforms`, `textures`, `vertex`, `surface`, `light`, `functions` | your own shader code |

## Shader code
Code is WGSL statements placed inside the engine's shader, so lighting, shadows and fog still apply. Uniforms are available by name; `textures = { mask = "rust", bump = "rust:normal" }` adds samplers called `mask(uv)`.

`surface` edits `s`: `albedo alpha normal rough metal emissive ao height reflectance clearcoat transmission subsurface unlit`. It reads `c`: `wpos wnormal uv color view dist ao edge front tag` and `time`.
`vertex` moves `p` (world position) and `n`; it reads `lp` (local position), `origin`, `uv`, `color`, `time`.
`light` edits the final `color: vec4<f32>` after lighting, for toon bands, rims or holograms; it reads `s` and `c`.
`behind(c)` is the distance to whatever is seen through this surface: water depth, soft shields.
WGSL needs `let` for constants, `var` for variables, and floats with a decimal point.

```lua file=materials/worn_doc.luau
return {
	uniforms = { paint = "#b8412c", wearAt = 0.6 }, rough = 0.4,
	surface = [[
		let n = noise3(c.wpos * 9.0) * 0.5 + noise3(c.wpos * 31.0) * 0.25;
		let worn = smoothstep(wearAt, wearAt + 0.08, c.edge + n * 0.14);
		s.albedo = mix(paint, vec3<f32>(0.55, 0.54, 0.52), worn);
		s.metal = worn;
		s.rough = mix(0.45, 0.3, worn) + (1.0 - c.ao) * 0.4;
	]],
}
```
```lua file=materials/holo_doc.luau
return {
	blend = "add", unlit = true, side = "double", uniforms = { tint = "#48e0ff" },
	vertex = [[ p += n * sin(p.y * 30.0 + time * 9.0) * 0.004; ]],
	surface = [[
		let rim = pow(1.0 - abs(dot(c.view, s.normal)), 2.0);
		let lines = 0.6 + 0.4 * sin(c.wpos.y * 160.0 - time * 6.0);
		s.albedo = tint * (rim * 2.0 + 0.15) * lines; s.alpha = 1.0;
	]],
}
```
```lua file=materials/toon_doc.luau
return { color = "#e8a13c", light = [[ let l = luma(color.rgb); color = vec4<f32>(color.rgb * (floor(l * 4.0 + 0.5) / 4.0) / max(l, 0.001), color.a); ]] }
```

## Noise library
In every shader: `noise2 noise3 fbm2(p,oct) fbm3 ridged2 cells2(p)` (x distance, y border distance, zw random), `hash11 hash21 hash22 hash33 hash31`, `curl3`, `rot2(a)`, `remap sat luma smin hsv palette srgb(r,g,b)`, shapes `sd_box sd_line fill`, constant `TAU`. Tiling versions for textures: `tnoise tfbm tridged tcells(uv, freq) bricks(uv, cols, rows, mortar) hexes(uv, freq)`.

## Changing at run time
`e:set("paint", "#ffffff")` affects one entity. `world.material("name", {...})` defines one from code. Library materials: `rock bark grass foliage_leaves foliage_pine water fabric skin leather eye trail`.
