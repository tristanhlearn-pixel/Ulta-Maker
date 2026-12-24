-- Sonar pulses that travel over a surface from `origin`. Lay it over a level, or use it as a floor.
return { rough = 0.6, uniforms = { base = "#10161c", tint = "#35ffb0", origin = vec3(0, 0, 0), speed = 4, every = 3 }, functions = [[
fn thin(q: vec2<f32>) -> f32 { let f = abs(fract(q - 0.5) - 0.5); let d = fwidth(q); let k = smoothstep(d * 1.6, d * 0.4, f); return max(k.x, k.y); }
]], surface = [[
	let d = distance(c.wpos, origin); let r = (time % every) * speed; let tail = exp(-max(r - d, 0.0) * 1.2) * step(d, r); let front = smoothstep(0.12, 0.0, abs(d - r));
	let g = thin(c.wpos.xz * 2.0); s.albedo = base; s.emissive = tint * ((tail * 0.5 + 0.05) * g + tail * 0.12 + front * 2.0) * exp(-d * 0.06);
]] }
