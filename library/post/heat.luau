-- Hot air over the lower half of the picture: deserts, fires, engines.
return { stage = "light", uniforms = { strength = 1 }, code = [[ let far = smoothstep(4.0, 40.0, min(depth_at(uv), 1000.0)); let n = vec2<f32>(noise2(vec2<f32>(uv.x * 34.0, uv.y * 60.0 + time * 3.0)), noise2(vec2<f32>(uv.x * 40.0 + 9.0, uv.y * 50.0 + time * 3.6))); color = scene(uv + n * 0.0035 * far * strength); ]] }
