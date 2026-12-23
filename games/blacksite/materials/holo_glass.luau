-- Coated window with a collimated reticle: the ring sits at infinity, so it stays on target when the gun moves.
return { blend = "premultiplied", side = "double", rough = 0.02, reflectance = 0.7, color = "#0c1210", uniforms = { on = 1.0, size = 0.0128 }, surface = [[
	let k = abs(dot(c.view, c.wnormal)); let a = sqrt(max(1.0 - k * k, 0.0)); let px = fwidth(a) + 0.00025; let ring = 1.0 - smoothstep(0.0009, 0.0009 + px, abs(a - size)); let dotm = 1.0 - smoothstep(0.0007, 0.0007 + px, a);
	let r = pow(1.0 - k, 3.0); s.albedo = vec3<f32>(0.006, 0.010, 0.009) + vec3<f32>(0.05, 0.07, 0.11) * r; s.alpha = 0.10 + r * 0.5; s.emissive = vec3<f32>(6.0, 0.35, 0.22) * max(ring, dotm) * on;
]] }
