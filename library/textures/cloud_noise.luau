-- Noise in three dimensions for `post/clouds`: 64 slices side by side, each repeating in every direction. Red is the billows, green the fine wisps.
return { size = 512, clamp = true, functions = [[
fn loop3(p: vec3<f32>, f: f32) -> vec3<f32> { return p - f * floor(p / f); }
fn cell3(p: vec3<f32>, f: f32) -> f32 {
	let q = p * f; let b = floor(q); var d = 1.0;
	for (var i = 0; i < 27; i++) { let o = vec3<f32>(vec3<i32>(i % 3, (i / 3) % 3, i / 9)) - 1.0; let v = b + o + hash33(loop3(b + o, f) + f * 7.0) - q; d = min(d, dot(v, v)); }
	return 1.0 - sqrt(d);
}
fn soft3(p: vec3<f32>, f: f32) -> f32 {
	let q = p * f; let b = floor(q); let t = q - b; let u = t * t * t * (t * (t * 6.0 - 15.0) + 10.0); var s = 0.0;
	for (var i = 0; i < 8; i++) { let o = vec3<f32>(vec3<i32>(i & 1, (i >> 1u) & 1, i >> 2u)); let g = hash33(loop3(b + o, f) + f * 3.0) * 2.0 - 1.0; let w = mix(1.0 - u, u, o); s += dot(g, t - o) * w.x * w.y * w.z; }
	return s;
}
]], code = [[
	let at = floor(uv * 512.0); let tile = floor(at / 64.0); let z = tile.y * 8.0 + tile.x;
	// One pixel around each slice repeats the other side, so blending never sees an edge.
	let p = vec3<f32>((at - tile * 64.0 - 0.5) / 62.0, z / 64.0);
	let billow = cell3(p, 4.0) * 0.625 + cell3(p, 8.0) * 0.25 + cell3(p, 16.0) * 0.125;
	let base = soft3(p, 4.0) * 0.6 + soft3(p, 8.0) * 0.3 + soft3(p, 16.0) * 0.15;
	let fine = cell3(p, 8.0) * 0.6 + cell3(p, 16.0) * 0.3 + cell3(p, 32.0) * 0.1;
	s.albedo = vec3<f32>(sat(0.45 + base * 0.75 + (billow - 0.55) * 0.75), sat(fine), 0.0); s.height = 0.5;
]] }
