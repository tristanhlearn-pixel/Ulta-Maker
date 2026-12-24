-- Bright cartoon water: flat colour by depth, moving cell lines and a clean foam edge.
return { blend = "alpha", rough = 0.15, unlit = true, uniforms = { shallow = "#4fd6d2", deep = "#1666a8", foam = "#ffffff", size = 1.6 }, surface = [[
	let d = behind(c); let q = c.wpos.xz / size + vec2<f32>(sin(time * 0.4 + c.wpos.z * 0.5), cos(time * 0.35 + c.wpos.x * 0.5)) * 0.12; let k = cells2(q + time * 0.05); let l = smoothstep(0.07, 0.03, k.y);
	s.albedo = mix(shallow, deep, sat(d * 0.35)); s.albedo = mix(s.albedo, foam, l * 0.35); let e = step(d, 0.22 + 0.08 * sin(time * 1.7 + noise2u(c.wpos.xz * 1.5) * 9.0)); s.albedo = mix(s.albedo, foam, e); s.alpha = max(mix(0.72, 0.95, sat(d * 0.5)), e);
]] }
