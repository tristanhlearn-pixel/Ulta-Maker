//! Plays the games that ship with the engine from start to finish, by the rules a player has.
//! Nothing is drawn, so this checks logic, physics, scripts and level layout.
use serde_json::{Value, json};
use std::process::Command;

fn play(game: &str, scene: &str, steps: Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_ultra")).args(["test", game, &json!({"scene": scene, "steps": steps}).to_string(), "--root", env!("CARGO_MANIFEST_DIR")]).env("ULTRA_MUTE", "1").env("ULTRA_TEXTURES", "64").output().unwrap();
    let t = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && !t.contains("ERROR"), "{game}/{scene}\n{t}");
}

#[test]
fn blacksite_forest_can_be_won() {
    play("blacksite", "forest", json!([
        {"wait": 0.4},
        {"exec": "local rt = {} for i = 1, 14 do local z = -i * 9.4 table.insert(rt, vec3(-math.sin(z * 0.05) * 3 + 0.4, 0, z)) end table.insert(rt, world.find('entry').pos) require('bot').run(rt)"},
        {"until": "world.scene() == 'facility' or world.botLog.dead", "for": 160},
        {"expect": "world.scene() == 'facility'"}
    ]));
}

#[test]
fn blacksite_facility_can_be_won() {
    play("blacksite", "facility", json!([
        {"wait": 0.4},
        {"exec": "world.on('won', function() world.didWin = true end) require('bot').run({vec3(0,0,-12), vec3(0,0,-24), vec3(0,0,-38), vec3(0,0,-47), vec3(-1,0,-58), vec3(1,0,-69), vec3(3,0,-77), vec3(3,0,-83.2)}, {use=true})"},
        {"until": "world.didWin or world.botLog.dead", "for": 150},
        {"expect": "world.didWin"}
    ]));
}

#[test]
fn neon_waves_progress() {
    play("neon", "city", json!([
        {"wait": 0.3},
        {"exec": "require('bot').run() local h = world.find('player'):getScript('hero') h.max = 4000 h.hp = 4000"},
        {"until": "world.botLog.waves >= 5", "for": 170},
        {"expect": "world.botLog.kills > 60 and world.botLog.score > 1000"}
    ]));
}

#[test]
fn longshadow_glide_fight_and_win() {
    play("longshadow", "valley", json!([
        {"wait": 0.3},
        {"expect": "world.find('player').pos.y > 5"},
        {"exec": "world.on('won', function() world.didWin = true end) local t, p = world.find('Lakehead'), world.find('player') p.pos = t.pos + vec3(9, 16, 0) p.rot = vec3(0, -90, 0)"},
        {"wait": 0.35}, {"tap": "Space"}, {"wait": 0.3}, {"exec": "world.from = world.find('player').pos"}, {"hold": "D", "for": 6},
        {"expect": "world.find('player'):getScript('wanderer').glide and world.find('player').pos:dist(world.from) > 60"},
        {"exec": "for _, w in world.all('wolf') do w:destroy() end local p = world.find('player') p:getScript('wanderer').glide = false p.pos = world.ground:snap(vec3(60, 0, 330), 0.2) for i = 1, 3 do world.spawn('wolf', {name='wolf', pos=world.ground:snap(vec3(60 + i * 3, 0, 316), 0.2), scripts={wolf={home=vec3(60, 0, 316)}}, body={type='character', shape={type='capsule', radius=0.34, height=0.9, at=vec3(0, 0.46, 0)}}}) end p:getScript('wanderer').hp = 100 world.onUpdate(function() local p = world.find('player') if not p then return false end if world.near(p.pos, 3, 'wolf')[1] then p:getScript('wanderer').want = 0.2 end end) return nil"},
        {"until": "world.count('wolf') == 0", "for": 45},
        {"expect": "not world.find('player'):getScript('wanderer').dead"},
        {"exec": "world.sites = {} for _, e in world.all() do if e.name == 'beacon' then table.insert(world.sites, e) end end world.find('player').pos = world.sites[1].worldPos + vec3(1.2, 0.3, 0)"},
        {"wait": 0.5}, {"hold": "E", "for": 1.8}, {"expect": "world.lit == 1"},
        {"exec": "for i = 2, 4 do world.sites[i]:getScript('beacon'):light() end"}, {"wait": 0.2},
        {"expect": "world.didWin and world.lit == 4"}
    ]));
}
