-- The player: body, body-worn camera, carbine handling, wounds.
local Spring, combat = require("spring"), require("combat")
local READY = { pos = vec3(0.128, -0.082, -0.205), rot = vec3(15, 25, -9) }
local HIP = { pos = vec3(0.092, -0.108, -0.225), rot = vec3(1.0, 3.5, -3) }
local ADS = { pos = vec3(0, -0.0790, -0.150), rot = vec3(0, 0, 0) }
local RUN = { pos = vec3(0.060, -0.150, -0.215), rot = vec3(-14, 52, -22) }
local function mix(a, b, t) return { pos = a.pos:lerp(b.pos, t), rot = a.rot:lerp(b.rot, t) } end
-- Rolls slightly into a strafe.
local function mv_roll(self, dt) self.roll = damp(self.roll or 0, input.move().x * 1.6, 6, dt) return self.roll end
return {
	params = { walk = 2.6, run = 5.2, mag = 30, rpm = 780 },
	start = function(self)
		local e = self.entity
		self.yaw, self.pitch, self.eye, self.lean = e.rot.y, 0, 1.58, 0
		self.ammo, self.spare, self.hp = self.mag, 150, 100
		self.kickPos, self.kickRot, self.sway, self.jolt = Spring.new(320, 0.52), Spring.new(260, 0.42), Spring.new(90, 0.6), Spring.new(130, 0.4)
		self.ads, self.sprint, self.alert, self.phase, self.cool, self.heat, self.press = 0, 0, 0, 0, 0, 0, 0
		self.r = rng(9)
		self.gun = world.spawn({ name = "carbine", model = "rifle", parent = world.camera, pos = READY.pos, rot = READY.rot })
		self.arms = world.spawn({ name = "arms", model = "fp_arms", parent = self.gun })
		self.arms:part("magHand").visible = false
		self.lamp = world.spawn({ name = "weapon light", parent = world.camera, pos = vec3(0.12, -0.08, -0.5), light = { type = "spot", color = "#eef3ff", intensity = 34, range = 45, angle = 17, softness = 0.75, shadows = true } })
		self.lamp.visible = false
		world.camera.lens({ fov = 74, near = 0.02 })
		input.grab(true)
		world.camera.rig = function(c, dt) self:view(c, dt) end
	end,
	update = function(self, dt)
		if self.dead then return end
		local e = self.entity
		local mv = input.move() local crouch = input.down("crouch")
		self.aiming = input.down("aim") and not self.reloading and self.sprint < 0.4
		local running = input.down("sprint") and mv.z < -0.3 and not self.aiming and not crouch
		self.sprint = damp(self.sprint, if running then 1 else 0, 9, dt)
		self.ads = damp(self.ads, if self.aiming then 1 else 0, 13, dt)
		local speed = (if running then self.run else self.walk) * (if crouch then 0.55 else 1) * (1 - self.ads * 0.35)
		self.move = (self.move or vec3(0, 0, 0)):lerp(quat(vec3(0, self.yaw, 0)) * mv * speed, 1 - math.exp(-9 * dt))
		local ok = e:walk(self.move, { jump = if input.pressed("jump") and self.onGround then 5.6 else nil })
		if ok and not self.onGround and (self.air or 0) > 0.25 then self.jolt:push(vec3(-60, 0, 0)) world.sound("boot", { volume = 0.9, pitch = 0.8 }) end
		self.air = if ok then 0 else (self.air or 0) + dt self.onGround = ok
		self.eye = damp(self.eye, if crouch then 1.02 else 1.58, 9, dt)
		self.lean = damp(self.lean, (if input.down("Q") then 1 else 0) - (if input.down("E") then 1 else 0), 9, dt)
		-- Stride drives the head, the gun and the sound of boots together.
		local v = self.move:flat():length() self.gait = damp(self.gait or 0, clamp(v / self.run, 0, 1), 8, dt)
		local was = math.floor(self.phase) self.phase += v * dt / (if running then 1.25 else 0.82)
		if ok and v > 0.5 and math.floor(self.phase) ~= was then world.sound("boot", { volume = 0.25 + self.gait * 0.5, vary = 0.22 }) self.jolt:push(vec3(-9 - self.gait * 26, self.r:range(-6, 6), (if was % 2 == 0 then 1 else -1) * (8 + self.gait * 20))) end
		-- Trigger.
		self.cool -= dt self.alert = math.max(0, self.alert - dt)
		if self.aiming then self.alert = 1.2 end
		if input.down("fire") and self.cool <= 0 and self.sprint < 0.35 and not self.reloading then
			if self.ammo > 0 then self:shoot() elseif input.pressed("fire") then world.sound("dry") self.cool = 0.2 if self.spare > 0 then self:reload() end end
		end
		self.heat = math.max(0, self.heat - dt * 2.2)
		if input.pressed("reload") and self.ammo < self.mag + 1 and self.spare > 0 and not self.reloading then self:reload() end
		if input.pressed("light") then self.lamp.visible = not self.lamp.visible self.gun:set("on", if self.lamp.visible then 1 else 0) world.sound("switch") end
		self.press = math.max(0, self.press - dt * 0.7) self.since = (self.since or 99) + dt
		if self.since > 5 then self.hp = math.min(100, self.hp + dt * 14) end
		world.postSet("bodycam", "hurt", clamp((1 - self.hp / 100) * 0.95, 0, 1)) world.postSet("bodycam", "soft", 1 + self.press * 2.6)
	end,
	shoot = function(self)
		self.ammo -= 1 self.cool = 60 / self.rpm self.alert = 1.6 self.heat = math.min(1, self.heat + 0.16)
		local cam, r = world.camera, self.r local k = 1 - self.ads * 0.45
		local muzzle = self.gun:toWorld(vec3(0, 0, -0.55))
		combat.fire(cam.pos, cam.quat.forward, { ignore = self.entity, spread = 0.12 + (1 - self.ads) * 1.1 + self.heat * 0.5 + self.gait * 1.6, damage = 38, team = "blue", tracer = if self.ammo % 5 == 0 then muzzle else nil })
		self.kickPos:push(vec3(r:range(-0.10, 0.10), 0.22 * k, 1.55 * k)) self.kickRot:push(vec3(62 * k, r:range(-34, 26) * k, r:range(-46, 46) * k)) self.jolt:push(vec3(22 * k, r:range(-15, 15) * k, r:range(-26, 26)))
		self.pitch = clamp(self.pitch + 0.34 * k, -88, 88) self.yaw += r:range(-0.17, 0.14) * k
		local f = self.gun.quat
		world.fx("muzzle", { pos = muzzle, dir = self.gun.forward }) world.fx("brass", { pos = self.gun:toWorld(vec3(0.028, 0.004, -0.02)), dir = (self.gun.right * 1 + self.gun.up * 0.45 + self.gun.forward * -0.25):unit() })
		world.sound("carbine", { volume = 0.95, vary = 0.06 }) world.sound("bolt", { volume = 0.35, vary = 0.1 })
		self.boltT = 1
	end,
	-- Strip the empty magazine, seat a fresh one, tap it, and drop the bolt when the gun ran dry.
	reload = function(self)
		self.reloading = true self.alert = 3
		world.run(function()
			local gun, arms = self.gun, self.arms local mag, left, hand = gun:part("mag"), arms:part("left"), arms:part("magHand") local dry = self.ammo == 0
			self.pose = { pos = vec3(0.095, -0.030, -0.275), rot = vec3(24, 34, -20) }
			world.tween(left, { pos = vec3(-0.05, -0.16, 0.16) }, 0.26, "in") wait(0.27) left.visible = false hand.visible = true hand.pos = vec3(-0.10, -0.14, 0.05)
			world.tween(hand, { pos = vec3(0, 0, 0) }, 0.18, "out") wait(0.19) world.sound("mag_out", { volume = 0.7 }) self.kickRot:push(vec3(-26, 0, 18))
			world.tween(mag, { pos = vec3(-0.03, -0.30, 0.07), rot = vec3(16, 0, 10) }, 0.24, "in") world.tween(hand, { pos = vec3(-0.03, -0.30, 0.07), rot = vec3(16, 0, 10) }, 0.24, "in") wait(0.42)
			mag.pos = vec3(-0.05, -0.30, 0.03) mag.rot = vec3(12, 0, 8) hand.pos = mag.pos hand.rot = mag.rot
			world.tween(mag, { pos = vec3(0, -0.055, 0.004), rot = vec3(2, 0, 0) }, 0.30, "smooth") world.tween(hand, { pos = vec3(0, -0.055, 0.004), rot = vec3(2, 0, 0) }, 0.30, "smooth") wait(0.33)
			world.tween(mag, { pos = vec3(0, 0, 0), rot = vec3(0, 0, 0) }, 0.07, "in") world.tween(hand, { pos = vec3(0, 0, 0), rot = vec3(0, 0, 0) }, 0.07, "in") wait(0.07) world.sound("mag_in", { volume = 0.8 }) self.kickPos:push(vec3(0, 0.75, 0)) self.kickRot:push(vec3(34, 0, -26))
			local take = math.min(self.mag + (if dry then 0 else 1) - self.ammo, self.spare) self.ammo += take self.spare -= take world.emit("ammo", self.ammo, self.spare) wait(0.16)
			if dry then world.tween(hand, { pos = vec3(0.005, 0.085, 0.045), rot = vec3(-14, 0, -8) }, 0.17, "smooth") wait(0.19) world.sound("bolt", { volume = 0.9, pitch = 0.85 }) self.boltT = 1 self.kickRot:push(vec3(18, -22, 14)) wait(0.08) end
			world.tween(hand, { pos = vec3(-0.05, -0.12, 0.02) }, 0.17, "in") wait(0.17) hand.visible = false hand.pos = vec3(0, 0, 0) hand.rot = vec3(0, 0, 0) left.visible = true self.pose = nil world.tween(left, { pos = vec3(0, 0, 0) }, 0.22, "out") wait(0.16) self.reloading = false
		end)
	end,
	view = function(self, c, dt)
		local e, l, t = self.entity, input.look(), world.time
		if self.dead then self.fall = math.min(1, (self.fall or 0) + dt * 1.7) local f = self.fall ^ 2 c.pos = e.pos + vec3(0, lerp(self.eye, 0.16, f), 0) c.rot = vec3(lerp(self.pitch, 4, f), self.yaw, 74 * f) return end
		local slow = 1 - self.ads * 0.35 self.yaw += l.x * slow self.pitch = clamp(self.pitch + l.y * slow, -85, 85) e.rot = vec3(0, self.yaw, 0)
		c.yaw, c.pitch = self.yaw, self.pitch
		local g, ph = self.gait or 0, self.phase * math.pi
		local bob = vec3(math.sin(ph) * 0.020, -math.abs(math.cos(ph)) * 0.034, 0) * g * (1 - self.ads * 0.6)
		local breath = math.sin(t * 1.55) * 0.0028
		local j = self.jolt:step(vec3(0, 0, 0), dt) * (1 - self.ads * 0.5)
		local tremble = vec3(noise.perlin(vec3(t * 1.1, 1, 0)), noise.perlin(vec3(t * 0.9, 5, 0)), noise.perlin(vec3(t * 0.7, 9, 0))) * (0.45 + self.press * 2.5 + g * 0.5) * (1 - self.ads * 0.6)
		local q = quat(vec3(0, self.yaw, 0))
		c.pos = e.pos + vec3(0, self.eye + breath, 0) + q * (bob + vec3(-self.lean * 0.34, -math.abs(self.lean) * 0.06, 0))
		c.rot = vec3(self.pitch + tremble.x + j.x * 0.12, self.yaw + tremble.y + j.y * 0.12, self.lean * 11 + tremble.z + j.z * 0.12 - mv_roll(self, dt))
		-- Weapon: blend stances, then add inertia, stride and recoil on top.
		local calm = smoothstep(0.5, 0.0, self.alert)
		self.calm = damp(self.calm or 1, calm, 6, dt)
		local p = mix(mix(HIP, READY, self.calm), RUN, self.sprint * (1 - self.ads))
		if self.pose then self.poseT = damp(self.poseT or 0, 1, 9, dt) self.lastPose = self.pose else self.poseT = damp(self.poseT or 0, 0, 8, dt) end
		if self.poseT > 0.01 and self.lastPose then p = mix(p, self.lastPose, self.poseT) end
		p = mix(p, ADS, smoothstep(0, 1, self.ads))
		local drag = if dt > 0 then vec3(clamp(-l.y / dt, -260, 260), clamp(-l.x / dt, -260, 260), 0) * 0.030 else vec3(0, 0, 0)
		local s = self.sway:step(drag, dt) * (1 - self.ads * 0.72) local kp, kr = self.kickPos:step(vec3(0, 0, 0), dt), self.kickRot:step(vec3(0, 0, 0), dt)
		local walk = vec3(math.sin(ph) * 0.0105, -math.abs(math.cos(ph)) * 0.0120, 0) * g * (1 + self.sprint) * (1 - self.ads * 0.85)
		self.gun.pos = p.pos + walk + kp * 0.055 + vec3(s.y * 0.0011, s.x * -0.0011, 0) + vec3(noise.perlin(vec3(t * 0.6, 0, 3)), noise.perlin(vec3(t * 0.7, 4, 3)) + breath, 0) * 0.0022 * (1 - self.ads * 0.7)
		self.gun.rot = p.rot + s + vec3(kr.x * 0.055, kr.y * 0.05, kr.z * 0.055) + vec3(math.cos(ph * 2) * 0.7, math.sin(ph) * 1.3, math.sin(ph) * 1.9) * g * (1 + self.sprint) * (1 - self.ads * 0.8)
		self.boltT = math.max(0, (self.boltT or 0) - dt * 17) local bt = math.sin(clamp(self.boltT, 0, 1) * math.pi) * 0.055
		self.gun:part("bolt").pos = vec3(0, 0, if self.ammo == 0 and self.boltT <= 0 then 0.052 else bt) self.gun:part("trigger").rot = vec3(if input.down("fire") then 9 else 0, 0, 0)
		self.fov = damp(self.fov or 74, 74 - self.ads * 17 + self.sprint * 5, 12, dt) c.lens({ fov = self.fov })
	end,
	suppress = function(self, k) self.press = math.min(1, self.press + k * 0.35) end,
	hurt = function(self, dmg, at, dir)
		if self.dead then return end
		self.hp -= dmg * 0.55 self.since = 0 self.press = 1 self.jolt:push(vec3(self.r:range(-90, 90), self.r:range(-90, 90), self.r:range(-120, 120))) world.sound("thud", { volume = 1 })
		if self.hp <= 0 then self.dead = true self.gun:destroy() self.lamp:destroy() world.sound("thud", { pitch = 0.6 }) world.emit("down") end
	end,
}
