return { texture = "ash_ground", size = 2.6, triplanar = true, rough = 1, surface = [[ s.albedo *= mix(0.5, 1.0, smoothstep(0.1, 0.8, c.ao)) * 1.1; ]] }
