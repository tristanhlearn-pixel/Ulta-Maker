return {
	params = { speed = 5, damage = 34 },
	start = function(self)
		input.grab(true)
		world.camera.rig = world.rigs.first(self.entity, { height = 1.65 }) world.camera.lens({ fov = 72, near = 0.02 })
		self.gun = world.spawn({ name = "gun", parent = world.camera, pos = vec3(0.16, -0.16, -0.38), shadows = false, model = (geo.box(0.045, 0.07, 0.34, { bevel = 0.006 }) + geo.cylinder(0.011, 0.2):rotate(vec3(90, 0, 0)):move(vec3(0, 0.012, -0.26)) + geo.box(0.036, 0.13, 0.05, { bevel = 0.006 }):rotate(vec3(-16, 0, 0)):move(vec3(0, -0.085, 0.09))):mat("#2a2c2f metal=0.7 rough=0.4") })
		self.kick, self.cool = 0, 0
		world.ui.set("hud", { { left = "50%", top = "50%", width = 4, height = 4, margin = -2, radius = 2, bg = "#ffffffcc" } })
	end,
	update = function(self, dt)
		local e, cam = self.entity, world.camera
		self.ground = e:walk(quat(vec3(0, cam.yaw or 0, 0)) * input.move() * self.speed * (if input.down("sprint") then 1.6 else 1), { jump = if input.pressed("jump") and self.ground then 6.5 else nil })
		self.cool -= dt self.kick = damp(self.kick, 0, 14, dt) self.gun.pos = vec3(0.16, -0.16, -0.38 + self.kick * 0.07) self.gun.rot = vec3(self.kick * 7, 0, 0)
		if input.down("fire") and self.cool <= 0 then
			self.cool = 0.11 self.kick = 1 world.sound("shot", { volume = 0.7, vary = 0.08 }) cam.shake(0.08)
			local h = world.ray(cam.pos, cam.quat.forward, 200, { ignore = e })
			if h and h.entity and h.entity:has("target") then h.entity:send("hurt", self.damage, cam.quat.forward) world.sound("hit", { volume = 0.5 }) end
		end
	end,
}
