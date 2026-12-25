//! Judges whether a game is finished: what can be measured is measured, and the rest becomes a scorecard
//! with pictures for somebody to fill in who has not made the game.
use super::{Out, Reply, Session, place};
use crate::script;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// All of a game's code of some kinds, as one text.
fn code(dir: &Path, kinds: &[&str]) -> String {
    let mut all = Vec::new();
    super::tree(dir, dir, &mut all);
    all.iter().filter(|f| f.ends_with(".luau") && (kinds.is_empty() || kinds.iter().any(|k| f.starts_with(&format!("{k}/"))))).filter_map(|f| std::fs::read_to_string(dir.join(f)).ok()).collect::<Vec<_>>().join("\n")
}

pub fn run(s: &mut Session, game: Option<String>, steps: Option<Vec<Value>>, r: &mut Reply) -> Out {
    // Everything has to load before anything else is worth judging.
    let mut c = Reply::default();
    s.check(game.clone(), &mut c)?;
    let broken: Vec<&str> = c.text.lines().filter(|l| l.starts_with("FAIL")).collect();
    let name = s.game.clone().unwrap_or_default();
    let dir = s.root.join("games").join(&name);
    let all = code(&dir, &[]);
    let play = code(&dir, &["scripts", "brains", "lib", "scenes", "prefabs"]);
    let own = |k: &str| super::count(&dir.join(k)) > 0;
    let mut stop: Vec<String> = Vec::new();
    let mut soon: Vec<String> = Vec::new();
    if !broken.is_empty() { stop.push(format!("{} files fail to load, see `check`", broken.len())); }
    let g = std::fs::read_to_string(dir.join("game.luau")).unwrap_or_default();
    if !g.contains("title") || g.contains("\"New game\"") { soon.push("it has no title of its own (`title` in game.luau)".into()); }
    if !g.contains("controls") { stop.push("the player is never told the keys (`controls` in game.luau fills the menu's page)".into()); }
    if !play.contains("world.sound") && !all.contains("sound =") && !play.contains("world.feel") { stop.push("it is silent: every action needs a sound".into()); }
    if !dir.join("icon.png").is_file() { soon.push("no icon.png; exports will use a picture of the first scene".into()); }
    let ends = ["win", "won", "lose", "lost", "dead", "die", "over", "goal", "finish", "score", "victory", "complete"];
    let low = play.to_lowercase();
    if !ends.iter().any(|w| low.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w)) { stop.push("nothing in the code looks like winning, losing or scoring. A toy may do without; a game needs an aim".into()); }
    if play.contains("input.pressed") && !play.contains("world.feel") && !play.contains("shake") && !play.contains("world.fx") { soon.push("actions have no visible answer: see `docs effects#Game feel`".into()); }
    if !own("materials") && !own("textures") && all.matches("material = \"#").count() > 6 && !all.contains("base =") { soon.push("almost everything is a plain colour: see `docs library` for surfaces, or `project` action \"find\"".into()); }

    let e = s.open(game, None, true, r)?;
    let wrong = place::report(e.world(), 6);
    let mut steps = steps.unwrap_or_default();
    let own_steps = !steps.is_empty();
    if own_steps {
        if !steps.iter().any(|s| s.get("shot").is_some()) { steps.push(json!({"shot": "end"})); }
    } else {
        // Without instructions somebody walks about, looks around and presses the usual buttons.
        steps = vec![json!({"wait": 0.5}), json!({"shot": "start"}), json!({"hold": "W", "for": 1.5}), json!({"look": [70, 0], "for": 0.6}), json!({"tap": "Mouse1"}), json!({"hold": ["W", "Shift"], "for": 1.5}), json!({"tap": "Space"}), json!({"wait": 0.3}), json!({"shot": "moving"}), json!({"look": [-140, 0], "for": 0.8}), json!({"tap": "Mouse1"}), json!({"wait": 6}), json!({"shot": "after ten seconds"})];
    }
    let mut p = Reply::default();
    let played = s.play(json!({"game": name, "steps": steps, "size": [960, 540]}), &mut p);
    let errors: Vec<_> = crate::logs::recent(400).into_iter().filter(|l| l.level == "error").map(|l| l.text.lines().next().unwrap_or_default().to_string()).collect();
    if let Err(m) = played { stop.push(format!("playing it failed: {m}")); }
    if p.error && own_steps { stop.push("the playtest's own checks failed".into()); }
    if !errors.is_empty() { stop.push(format!("errors while playing: {}", errors[0])); }
    for l in p.text.lines().filter(|l| l.contains(" - ")) { soon.push(l.trim().into()); }
    let e = s.engine.as_mut().unwrap();
    if script::exec(e.world(), "world.camera.rig == nil and world.camera.pos == vec3(0, 2, 8)", Duration::from_secs(5)).is_ok_and(|t| t == "true") { soon.push("no camera was ever set up".into()); }
    crate::logs::drain();

    r.line(if stop.is_empty() { "Nothing measurable stands in the way.".into() } else { format!("NOT FINISHED:\n{}", stop.iter().map(|x| format!("  - {x}")).collect::<Vec<_>>().join("\n")) });
    if !wrong.is_empty() { r.line(format!("In the wrong place:\n{}", wrong.iter().map(|x| format!("  - {x}")).collect::<Vec<_>>().join("\n"))); }
    if !soon.is_empty() { r.line(format!("Worth doing:\n{}", soon.iter().map(|x| format!("  - {x}")).collect::<Vec<_>>().join("\n"))); }
    r.line(CARD);
    r.images.append(&mut p.images);
    r.error = !broken.is_empty();
    Ok(())
}

const CARD: &str = "
Scorecard for the pictures and a playtest. Makers judge their own work too kindly, so have somebody else fill it in: a fresh AI with only these pictures and the game's name, if you can start one. 1 is a placeholder, 3 is a decent hobby project, 5 is what a studio would sell. Anything under 3 has to be worked on before the game is called done; the first round is a draft.
  1. Read      Within two seconds of looking: who am I, where can I go, what is dangerous?
  2. Light     One clear mood; the eye goes to what matters; neither flat nor muddy.
  3. Surfaces  Materials look like something, at a believable scale; edges, wear and variation instead of plain colour.
  4. Place     It seems made by somebody: groups, paths, landmarks, things standing where they would stand.
  5. Feel      Every action answers at once with motion, sound and effect; the camera is calm and never lost.
  6. Aim       Without being told, a player knows what to do, gets better at it, and can win or lose.";
