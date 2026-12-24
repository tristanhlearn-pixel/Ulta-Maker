-- Grained leather; tint it with color.
return { rough = 0.55, surface = [[ let k = cells2(c.uv * 160.0); s.albedo *= 0.75 + 0.35 * smoothstep(0.0, 0.2, k.y); s.rough = 0.48 + 0.25 * smoothstep(0.2, 0.0, k.y); s.albedo = mix(s.albedo, s.albedo * 2.2 + 0.015, smoothstep(0.6, 0.8, c.edge) * 0.5); ]] }
