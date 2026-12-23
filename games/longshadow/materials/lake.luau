-- Lakes and sea: moving waves, depth colour, shoreline foam and sky reflection. Put it on a plane.
return { blend = "alpha", rough = 0.06, reflectance = 0.5, uniforms = { shallow = "#4c7a72", deep = "#0a2430", clarity = 3.2, waves = 0.45, flowDir = vec3(0.6, 0, 0.4) }, functions = [[
fn wave_h(p: vec2<f32>, t: f32, d: vec2<f32>) -> f32 { return noise2(p * 0.22 + d * t * 0.35) * 0.55 + noise2(rot2(0.8) * p * 0.6 - d * t * 0.6) * 0.27 + noise2(rot2(2.1) * p * 1.7 + d.yx * t * 0.9) * 0.1 + noise2(rot2(4.0) * p * 4.3 - d.yx * t * 1.3) * 0.035; }
]], surface = [[
	let p = c.wpos.xz; let e = 0.06 + c.dist * 0.002; let d = flowDir.xz; let h = wave_h(p, time, d);
	let k = waves * mix(0.55, 0.12, smoothstep(20.0, 500.0, c.dist)) / e;
	s.normal = normalize(vec3<f32>((h - wave_h(p + vec2<f32>(e, 0.0), time, d)) * k, 1.0, (h - wave_h(p + vec2<f32>(0.0, e), time, d)) * k));
	let depth = behind(c); let k2 = exp(-depth / clarity);
	s.albedo = mix(deep, shallow, k2) * 0.55;
	let edge = smoothstep(0.55, 0.0, depth * abs(c.view.y) + h * 0.35) * smoothstep(-0.1, 0.35, noise2(p * 2.6 + h * 2.0 + time * 0.2) + 0.25);
	s.albedo = mix(s.albedo, vec3<f32>(0.8), edge); s.rough = mix(0.05 + smoothstep(30.0, 900.0, c.dist) * 0.22, 0.8, edge);
	let fres = pow(1.0 - sat(dot(c.view, s.normal)), 4.0);
	s.alpha = sat(max(1.0 - k2 * 0.94, max(edge, fres))) * smoothstep(0.0, 0.12, depth);
]] }
