# Multiplayer

One player hosts, the others join over the local network or the internet (UDP; the host's router must forward the port). The host decides: it makes the shared things, and everybody sees them. No server or account is needed.

```lua
world.net.start({ port = 7777, players = 8, name = "Ada" })          -- host
world.net.join("192.168.1.20:7777", { name = "Bob" })                -- everyone else; without a port, 7777
```
`world.on("net joined", function(id, name) end)`, `"net left"`, `"net failed"` (with a reason) and `"net spawned"` (with the entity) tell what happens. `world.net` has `on`, `isHost`, `me` (your number; the host is 1) and `players` (`id name ping`). `world.net.load("scene")` takes everybody to another scene, `world.net.leave()` ends it.

## Shared things
```lua
-- in the scene, on the host: a hero for everyone who comes
world.on("net joined", function(id)
	if world.net.isHost then world.net.spawn("hero", { pos = vec3(id * 2, 0, 0), owner = id, data = { hp = 100 }, sync = { "hp" } }) end
end)
```
`world.net.spawn(prefab, {...})` makes a prefab for everybody, also for players who come later. `owner` is the player whose machine moves it (the host if left out); position and rotation follow on all the others, smoothly. Fields named in `sync` reach everyone when the owner or the host changes them; `onSync(e, field, value)` hears of it. Destroying it on the host removes it everywhere.

The same script runs on every machine. `self.entity.mine` says whether this one is in charge:
```lua file=scripts/net_hero_doc.luau
return {
	params = { speed = 5 },
	update = function(self, dt)
		local e = self.entity
		if e.mine then
			local m = input.move()
			e:walk(m * self.speed)
			if m:length() > 0.1 then e.rot = vec3(0, m:yaw(), 0) end
			if input.pressed("Mouse1") then world.net.send("shoot", { from = e.pos, dir = e.forward }) end
		end
		local v = if e.mine then e.vel else e.velocity or vec3(0, 0, 0)      -- `velocity` is how fast a followed one moves
		e:blend({ idle = 1 - math.min(v:length() / self.speed, 1), run = math.min(v:length() / self.speed, 1) })
	end,
}
```

## Messages
```lua run
world.net.receive("shoot", function(data, from) end)                         -- `from` is the player's number
world.net.send("shoot", { from = vec3(0, 0, 0), dir = vec3(0, 0, -1) })       -- to everybody else
world.net.send("whisper", { text = "psst" }, { to = 2 })
world.net.send("aim", vec3(0, 20, 0), { fast = true })                        -- the newest matters, a lost one does not
```
Data can be numbers, strings, booleans, vectors and tables of them. Without a connection these calls do nothing, so the same game plays alone.

Let the host judge what matters: a guest sends "I shot in this direction", the host checks what was hit and lowers `hp`. Never take a guest's word for a hit or a score.

## Trying it out
`play` runs several players at once, each in an engine of its own: `steps` is the host, `guests` a list of further step lists.
```
{ "steps":  [{"exec": "world.net.start({ port = 7790 })"}, {"until": "#world.all('player') == 2", "for": 15}, {"wait": 2}, {"shot": "host"}],
  "guests": [[{"exec": "world.net.join('127.0.0.1:7790')"}, {"until": "#world.all('player') == 2", "for": 15}, {"hold": ["W"], "for": 1}, {"shot": "guest"}]] }
```
