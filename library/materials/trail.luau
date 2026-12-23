-- Default look for world.trail: glowing core that fades to the sides.
return { blend = "add", unlit = true, side = "double", surface = [[ let k = 1.0 - abs(c.uv.x * 2.0 - 1.0); s.albedo = c.color.rgb * 2.0; s.alpha = c.color.a * k * k; ]] }
