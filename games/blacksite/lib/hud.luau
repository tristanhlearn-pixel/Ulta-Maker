-- Recorder overlay, radio subtitles, objective line and fades. Deliberately sparse.
local H = {}
function H.start(world, o)
	H.clock = o.clock or (6 * 3600 + 41 * 60 + 12)
	world.ui.set("cam", {
		{ id = "rec", text = "REC", size = 15, right = 34, top = 24, color = "#e6e8e6", shadow = true }, { id = "dot", right = 72, top = 28, width = 9, height = 9, radius = 5, bg = "#d8362c" },
		{ id = "time", text = "", size = 15, right = 34, top = 46, color = "#cfd3cf", shadow = true }, { text = "UNIT 3-1  AXN CAM 02", size = 15, right = 34, top = 68, color = "#cfd3cf", shadow = true },
		{ id = "obj", text = "", size = 17, left = 36, top = 26, color = "#dfe3df", shadow = true },
		{ id = "sub", text = "", size = 21, bottom = 58, left = 0, width = "100%", textAlign = "center", color = "#eef0ec", shadow = true },
		{ id = "ammo", text = "", size = 20, right = 40, bottom = 36, color = "#dfe3df", shadow = true },
	})
	world.ui.set("fade", { { id = "black", left = 0, top = 0, width = "100%", height = "100%", bg = "#000000ff" }, { id = "card", text = "", size = 30, top = "45%", left = 0, width = "100%", textAlign = "center", color = "#d9dcd8" } })
	local t0 = world.time
	world.every(0.25, function() local t = H.clock + world.time - t0 world.ui.update("cam", "time", { text = string.format("2031-10-19  %02d:%02d:%02d", t // 3600 % 24, t // 60 % 60, t // 1 % 60) }) world.ui.update("cam", "dot", { visible = world.time % 1.4 < 0.9 }) end)
	world.on("ammo", function(n, spare) world.ui.update("cam", "ammo", { text = `{n} / {spare}` }) if H.ammoT then world.cancel(H.ammoT) end H.ammoT = world.after(2.2, function() world.ui.update("cam", "ammo", { text = "" }) end) end)
end
function H.fade(from, to, time, done) local v = { a = from } local last = -1 world.tween(v, { a = to }, time, "smooth", done) local u u = world.onUpdate(function() local a = math.floor(clamp(v.a, 0, 1) * 255) if a ~= last then last = a world.ui.update("fade", "black", { bg = string.format("#000000%02x", a) }) end if v.a == to then return false end end) end
function H.card(text) world.ui.update("fade", "card", { text = text }) end
function H.objective(text) world.ui.update("cam", "obj", { text = text }) world.sound("radio", { volume = 0.35 }) end
-- Queued radio lines: H.say({ {"KESTREL", "text", seconds}, ... })
function H.say(lines) H.talk = (H.talk or 0) + 1 local me = H.talk world.run(function() for _, l in lines do if H.talk ~= me then return end world.ui.update("cam", "sub", { text = `{l[1]}:  {l[2]}` }) world.sound("radio", { volume = 0.4, vary = 0.1 }) wait(l[3] or 2.6) end if H.talk == me then world.ui.update("cam", "sub", { text = "" }) end end) end
return H
