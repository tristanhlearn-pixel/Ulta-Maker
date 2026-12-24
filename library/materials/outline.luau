-- An outline shell: spawn the same model again with this material as a child. `width` in metres.
return { unlit = true, side = "back", uniforms = { tint = "#0a0a0f", width = 0.018 }, vertex = [[ p += n * width * clamp(distance(p, view.world_position) * 0.25, 0.35, 6.0); ]], surface = [[ s.albedo = tint; ]] }
