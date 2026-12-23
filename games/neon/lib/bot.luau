-- Plays by the player's rules for automated tests: kites, aims at the nearest foe, dashes, throws charges.
local B = {}
function B.run()
	local log = { kills = 0, waves = 0, minHp = 999 } world.botLog = log local down, once, mv, at = {}, {}, vec3(0, 0, 0), nil
	input.down = function(k) return down[k] == true end input.pressed = function(k) if once[k] then once[k] = nil return true end return false end input.move = function() return mv end input.cursorOn = function() return at end
	world.on("dead", function() log.kills += 1 end) local W = require("waves")
	world.onUpdate(function()
		local p = world.find("player") if not p then return false end local h = p:getScript("hero") log.minHp = math.min(log.minHp, h.hp) log.waves, log.score = W.n, W.score if h.dead then log.dead = true return false end
		if W.picking then once["1"] = true return end
		local foes = world.near(p.pos, 24, "foe") local f = foes[1] down.fire = f ~= nil at = f and f.pos + vec3(0, 1, 0)
		local away = vec3(0, 0, 0) for i, q in foes do if i > 8 then break end local d = (p.pos - q.pos):flat() away += d:unit() / math.max(d:length(), 0.5) end
		mv = away * 3 - p.pos:flat() * 0.05 + vec3(math.sin(world.time * 0.7), 0, math.cos(world.time * 0.9)) * 0.4 if mv:length() > 1 then mv = mv:unit() end
		if f and f.pos:dist(p.pos) < 2.2 then once.dash = true end if #foes > 7 then once.nade = true end
	end)
end
return B
