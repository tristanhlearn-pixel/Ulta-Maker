-- Travel on foot, by glider, and with a blade. Stamina ties sprinting, dodging and gliding together.
return {
	params = { walk = 2.0, run = 5.4, sprint = 8.6, hp = 100 },
	start = function(self)
		local e = self.entity self.max, self.stam, self.v, self.fall, self.combo, self.swing, self.hurtT = self.hp, 100, vec3(0, 0, 0), 0, 0, 0, 9 self.r = rng(2)
		self.sword = world.spawn({ name = "sword", model = "sword", parent = e:bone("handR"), pos = vec3(0, -0.075, -0.02), rot = vec3(-96, 0, 0) }) world.spawn({ name = "cloak", model = "cloak", parent = e:bone("chest"), pos = vec3(0, 0.02, 0) })
		self.glider = world.spawn({ name = "glider", model = "glider", parent = e, pos = vec3(0, 2.55, -0.45), scale = vec3(0.01, 0.01, 0.01) }) self.glider.visible = false self.tip = world.spawn({ name = "tip", parent = self.sword, pos = vec3(0, 0.82, 0) }) e:play("idle") input.grab(true)
	end,
	update = function(self, dt)
		if self.dead then return end local e, cam = self.entity, world.camera
		local want = quat(vec3(0, cam.yaw or 0, 0)) * input.move() local m = math.min(want:length(), 1) self.hurtT += dt if self.hurtT > 6 then self.hp = math.min(self.max, self.hp + 9 * dt) end
		local water = e.pos.y < -0.9 local fast = input.down("sprint") and self.stam > 0 and m > 0.2 and not self.glide local speed = if self.roll then 9.5 elseif fast then self.sprint elseif input.down("crouch") then self.walk else self.run if water then speed *= 0.45 end if self.swing > 0 then speed *= 0.35 end
		if input.pressed("dodge") and self.ground and self.stam > 18 and not self.roll and m > 0.1 then self.stam -= 18 self.roll = 0.42 self.rollDir = want:unit() world.sound("whoosh", { volume = 0.5, pitch = 0.8 }) end
		if self.roll then self.roll -= dt want = self.rollDir if self.roll <= 0 then self.roll = nil end end
		-- Glide: jump again in the air. Forward speed trades against height; wind over slopes lifts.
		if self.glide then
			self.stam -= 1.6 * dt local gr = world.ground:height(e.pos.x, e.pos.z) local slopeLift = math.max(0, world.ground:normal(e.pos.x, e.pos.z):flat():dot(vec3(-0.8, 0, 0.6))) * 6 * smoothstep(90, 10, e.pos.y - gr)
			self.gv = (self.gv or e.forward * 9):lerp((if m > 0.1 then want:unit() else e.forward) * (if m > 0.1 then 17 else 11), 1 - math.exp(-1.1 * dt)) self.sink = damp(self.sink or 0, -2.6 + slopeLift, 1.8, dt) local ok = e:walk(self.gv + vec3(0, self.sink, 0), { fly = true }) local side = angleDiff(self.gv:yaw(), (if m > 0.1 then want:yaw() else self.gv:yaw())) self.bank = damp(self.bank or 0, clamp(side * 0.7, -34, 34), 4, dt) e.rot = vec3(0, dampAngle(e.rot.y, self.gv:yaw(), 5, dt), self.bank)
			self.gt = (self.gt or 0) + dt if (ok and self.gt > 0.4) or e.pos.y - gr < 0.5 or input.pressed("glide") or self.stam <= 0 or e.pos.y < 0 then self.glide = false self.v = self.gv world.tween(self.glider, { scale = vec3(0.01, 0.01, 0.01) }, 0.16, "in", function() self.glider.visible = false end) world.sound("cloth", { volume = 0.5 }) e.rot = vec3(0, e.rot.y, 0) if self.windS then self.windS:stop(0.5) self.windS = nil end end
			e:blend({ glide = 1, idle = 0, walk = 0, run = 0, sprint = 0, jump = 0 }) self.air = 1 self.ground = false return
		end
		self.v = self.v:lerp(want * speed, 1 - math.exp(-(if self.ground then 10 else 2) * dt)) local jump = nil if input.pressed("jump") and self.ground then jump = 7.6 end
		local ok, n, vy = e:walk(self.v, { jump = jump, slope = 52, step = 0.45 }) if ok and not self.ground and (self.air or 0) > 0.3 then world.sound("land", { volume = clamp((self.fall or 0) / 14, 0.2, 1) }) world.fx("dust", { pos = e.pos }) if self.fall > 19 then self:hurt((self.fall - 19) * 7) end end if not ok then self.fall = -(vy or 0) end self.air = if ok then 0 else (self.air or 0) + dt self.ground = ok
		if input.pressed("glide") and not ok and self.air > 0.22 and self.stam > 8 and e.pos.y - world.ground:height(e.pos.x, e.pos.z) > 2.2 then self.glide = true self.gt = 0 self.sink = math.max(vy or 0, -4) self.gv = self.v:flat() + e.forward * 3 self.glider.visible = true world.tween(self.glider, { scale = vec3(1, 1, 1) }, 0.22, "back") world.sound("cloth") self.windS = world.sound("wind", { loop = true, volume = 0.5, fade = 0.6 }) end
		self.stam = clamp(self.stam + (if fast then -11 elseif ok then 24 else 0) * dt, 0, 100)
		local s = self.v:flat():length() if s > 0.3 and self.swing <= 0 then e.rot = vec3(0, dampAngle(e.rot.y, self.v:yaw(), 10, dt), 0) end
		local w, r, sp = clamp(s / self.walk, 0, 1), smoothstep(self.walk, self.run, s), smoothstep(self.run, self.sprint, s) e:blend(if ok or self.air < 0.15 then { idle = 1 - w, walk = w * (1 - r), run = w * r * (1 - sp), sprint = w * r * sp, jump = 0, glide = 0 } else { jump = 1, idle = 0, walk = 0, run = 0, sprint = 0, glide = 0 })
		e:turnBone("hips", if self.roll then vec3(-360 * (1 - self.roll / 0.42), 0, 0) else nil)
		-- Swordplay: two alternating cuts, each steering toward the nearest threat.
		self.swing = math.max(0, self.swing - dt) if input.pressed("attack") then self.want = 0.25 end self.want = math.max(0, (self.want or 0) - dt)
		if self.want > 0 and self.swing < 0.18 and not self.roll and ok then self.want = 0 self.swing = 0.6 self.combo += 1 local foe = world.near(e.pos, 4.5, "wolf")[1] if foe then local d = (foe.pos - e.pos):flat() e.rot = vec3(0, d:yaw(), 0) self.v = d:unit() * math.min(8, math.max(0, d:length() - 1.3) * 7) else self.v = e.forward * 4 end e:play(if self.combo % 2 == 1 then "slash" else "slash2", { layer = "hit", mask = "spine", loop = false, restart = true, fade = 0.05 }) world.trail(self.tip, { width = 0.05, endWidth = 0.01, life = 0.12, color = "#dfe6ee", material = "arc" }) world.sound("whoosh", { volume = 0.6, vary = 0.15 }) end
	end,
	onAnim = function(self, ev)
		local e = self.entity if ev == "step" and self.ground then world.sound(if e.pos.y < 0.4 then "wade" else "grass_step", { volume = 0.2 + self.v:length() * 0.03, vary = 0.25 }) if self.v:length() > 7 then world.fx("dust", { pos = e.pos, scale = 0.5 }) end end
		if ev == "cut" then local c = e.pos + vec3(0, 0.9, 0) + e.forward * 1.2 for _, w in world.near(c, 1.9, "wolf") do if e.forward:angle((w.pos - e.pos):flat()) < 95 then w:send("hurt", 38, (w.pos - e.pos):flat():unit()) world.fx("cut", { pos = w.pos + vec3(0, 0.6, 0), dir = e.right * -1 }) world.camera.shake(0.18) world.timeScale(0.12) world.run(function() wait(0.008) world.timeScale(1) end) end end end
	end,
	hurt = function(self, n, dir) if self.dead or self.roll then return end self.hp -= n self.hurtT = 0 self.v += (dir or vec3(0, 0, 0)) * 5 world.camera.shake(0.35) world.sound("grunt", { volume = 0.8, vary = 0.1 }) world.postSet("wound", "k", 1) if self.hp <= 0 then self.dead = true self.sword:detach() self.sword:body({ type = "dynamic", shape = "box", mass = 1.5 }) self.entity:ragdoll((dir or vec3(0, 0, 0)) * 3 + vec3(0, 1, 0)) world.emit("fallen") end end,
}
