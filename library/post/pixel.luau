-- Chunky pixels with a limited palette. `block` is the pixel size, `steps` the shades per colour.
return { uniforms = { block = 4, steps = 10 }, code = [[
	let u = (floor(px / block) + 0.5) * block / size; let x = pow(scene(u), vec3<f32>(1.0 / 2.2)); let b = vec2<u32>(floor(px / block)) % 2u; let dither = (f32(b.x ^ b.y) + f32(b.y) * 2.0) / 4.0 - 0.375;
	color = pow(floor(x * steps + 0.5 + dither * 0.8) / steps, vec3<f32>(2.2));
]] }
