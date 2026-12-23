-- Light bakes: a room lit only by sun through a window, with coloured walls.
return { env = { sunElevation = 38, sunAzimuth = 70, clouds = 0.4 }, build = function(world)
	local function box(sx, sy, sz, x, y, z, m) world.spawn({ name = "wall", model = geo.box(sx, sy, sz), pos = vec3(x, y, z), material = m, body = "static" }) end
	local grey = "#b9b4aa rough=0.85"
	box(8, 0.4, 8, 0, -0.2, 0, "#8d8578 rough=0.35") box(8, 0.4, 8, 0, 4.2, 0, grey)
	box(0.4, 4, 8, -4, 2, 0, "#a8402f rough=0.8") box(8, 4, 0.4, 0, 2, -4, grey) box(8, 4, 0.4, 0, 2, 4, grey)
	box(0.4, 1, 8, 4, 0.5, 0, "#3f7a4a rough=0.8") box(0.4, 0.8, 8, 4, 3.6, 0, "#3f7a4a rough=0.8") box(0.4, 2.2, 2.6, 4, 2.1, -2.7, "#3f7a4a rough=0.8") box(0.4, 2.2, 2.6, 4, 2.1, 2.7, "#3f7a4a rough=0.8")
	world.spawn({ name = "ball", model = geo.sphere(0.6), pos = vec3(-1.4, 0.6, -1), material = "#d8d8d8 metal=1 rough=0.08" })
	world.spawn({ name = "cube", model = geo.box(1, 2, 1, { bevel = 0.03 }), pos = vec3(1.2, 1, -2), rot = vec3(0, 24, 0), material = grey })
	world.camera.pos = vec3(-0.6, 1.8, 3.4) world.camera:lookAt(vec3(0, 1.4, -2))
	if not world.noBake then print(world.bakeLight({ volumes = { { center = vec3(0, 2, 0), size = vec3(8, 4, 8), cell = 0.5 } }, probes = { { center = vec3(0, 2, 0), size = vec3(8, 4.2, 8) } } })) end
	world.fogBox({ center = vec3(0, 2, 0), size = vec3(8, 4, 8), density = 0.12 })
end }
