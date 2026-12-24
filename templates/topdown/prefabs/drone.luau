return {
	model = geo.merge({
		geo.sphere(0.3, { segs = 32 }):scale(vec3(1, 0.72, 1)):mat("droid_shell"):color("#7a2f28"),
		geo.torus(0.42, 0.05, { segs = 40, sides = 12 }):mat("droid_frame"),
		geo.sphere(0.11, { segs = 20 }):move(vec3(0, 0.02, -0.23)):mat("#ff4a30 glow=6"),
	}),
	body = { type = "kinematic", shape = "sphere" }, tags = { "enemy" }, script = "drone",
}
