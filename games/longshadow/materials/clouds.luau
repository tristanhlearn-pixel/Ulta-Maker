-- Drifting cumulus lit by the sun: density by layered noise, brightness by how much cloud lies sunward.
return { unlit = true, fog = false, blend = "alpha", side = "double", uniforms = { sunDir = vec3(0, 1, 0), lit = "#ffffff", shade = "#8a98ab", cover = 0.46, speed = 9.0 }, functions = [[
fn dens(p: vec2<f32>, cover: f32) -> f32 { let w = vec2<f32>(fbm2(p * 0.6 + 3.0, 3), fbm2(p * 0.6 + 9.0, 3)) * 0.55; let b = fbm2(p + w, 7) * 0.5 + 0.5; let m = fbm2(p * 0.22 + 4.0, 3) * 0.35; return smoothstep(1.0 - cover - 0.08, 1.0 - cover + 0.26, b + m); }
]], surface = [[
	let p = (c.wpos.xz + vec2<f32>(time * speed, time * speed * 0.35)) * 0.00062; let d = dens(p, cover); let sd = normalize(sunDir.xz + 1e-4) * mix(0.16, 0.04, sat(sunDir.y)); var occ = 0.0; for (var i = 1; i <= 4; i++) { occ += dens(p + sd * f32(i) * 0.45, cover) * 0.25; }
	let up = -c.view; let toward = pow(sat(dot(up, sunDir)), 9.0); let edge = 1.0 - smoothstep(0.0, 0.85, d); let l = exp(-occ * 1.9) * (1.0 - d * 0.25); s.albedo = mix(shade, lit * 1.15, l) + lit * toward * edge * 0.9; let hz = smoothstep(0.02, 0.14, up.y); s.alpha = smoothstep(0.02, 0.75, d) * hz * 0.96;
]] }
