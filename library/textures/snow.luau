-- Soft snow.
return { size = 512, relief = 0.02, code = [[ let n = tfbm(uv, 5.0, 6); s.height = 0.5 + n * 0.5; s.albedo = mix(vec3<f32>(0.72, 0.77, 0.86), vec3<f32>(0.90, 0.92, 0.95), sat(n + 0.6)); s.rough = 0.72 - step(0.93, hash21(px)) * 0.4; ]] }
