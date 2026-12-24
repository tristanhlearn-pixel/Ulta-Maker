//! Screen interface from Luau tables: HUDs, menus and prompts.
use crate::script::{Owned, opts::*};
use bevy::prelude::*;
use bevy::ui::FocusPolicy;
use mlua::prelude::*;
use std::collections::HashMap;

#[derive(Resource, Default)]
pub struct Ui {
    roots: HashMap<String, Entity>,
    ids: HashMap<(String, String), Entity>,
    /// Buttons pressed since the last check: `(screen, id)`.
    pub clicks: Vec<(String, String)>,
    fonts: HashMap<String, Handle<Font>>,
}

/// The letters everything uses unless it asks for others, built in so that they are always there.
const BODY: &[u8] = include_bytes!("../library/fonts/body.ttf");

/// The bytes of a font: `body bold title mono`, a file in the game's `fonts/`, or `files/x.ttf`.
pub fn font_file(w: &World, name: &str) -> LuaResult<Vec<u8>> {
    let lib = crate::script::library(&w.resource::<crate::app::Root>().0).join("fonts");
    let own = w.get_resource::<crate::script::Game>().map(|g| g.dir.join("fonts"));
    let plain = !name.contains(['/', '\\', '.']);
    let list = |d: &std::path::Path| std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".ttf")?.to_string())).collect::<Vec<_>>();
    let found = if plain { own.iter().chain([&lib]).map(|d| d.join(format!("{name}.ttf"))).find(|f| f.is_file()) } else { Some(crate::script::game_file(w, name)?) };
    let Some(f) = found else { let have: Vec<String> = own.iter().chain([&lib]).flat_map(|d| list(d)).collect(); return err(unknown("font", name, have.iter().map(|s| s.as_str()))) };
    let b = std::fs::read(&f).map_err(|e| LuaError::runtime(format!("{}: {e}", f.display())))?;
    if ab_glyph::FontRef::try_from_slice(&b).is_err() { return err(format!("{name} is not a font this engine can read (use .ttf or .otf)")); }
    Ok(b)
}

fn font(w: &mut World, name: &str) -> LuaResult<Handle<Font>> {
    if let Some(h) = w.resource::<Ui>().fonts.get(name) { return Ok(h.clone()); }
    let b = font_file(w, name)?;
    let h = w.resource_mut::<Assets<Font>>().add(Font::from_bytes(b));
    w.resource_mut::<Ui>().fonts.insert(name.into(), h.clone());
    Ok(h)
}

#[derive(Component)]
struct Button_(String, String);
#[derive(Component)]
struct Hover(Color, Color);

/// Finds what the pointer is on, and presses it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Clicks;

pub fn plugin(app: &mut App) {
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(&Handle::default(), Font::from_bytes(BODY.to_vec()));
    app.init_resource::<Ui>().add_systems(PreUpdate, scale).add_systems(PreUpdate, clicks.in_set(Clicks).after(bevy::ui::UiSystems::Focus).after(bevy::input::InputSystems));
}

/// Interfaces are laid out as if the view were 900 pixels high, so they keep their proportions on
/// every screen, in the editor and in pictures.
fn scale(cam: Query<&Camera, With<crate::env::MainCamera>>, mut s: ResMut<UiScale>) {
    let Some(h) = cam.iter().next().and_then(|c| c.logical_viewport_size()).map(|v| v.y) else { return };
    let k = (h / 900.0).clamp(0.25, 6.0);
    if (s.0 - k).abs() > 0.002 { s.0 = k; }
}

/// Tests the buttons directly rather than through Bevy's `Interaction`, which needs a window: this way
/// playtests and the editor's own view of a game can press them too.
#[allow(clippy::type_complexity)]
fn clicks(win: Query<(&Window, &bevy::window::CursorOptions), With<bevy::window::PrimaryWindow>>, fake: Option<Res<crate::script::world_api::FakeMouse>>, cam: Query<&Camera, With<crate::env::MainCamera>>, down: Res<ButtonInput<MouseButton>>, mut q: Query<(&ComputedNode, &bevy::ui::ComputedStackIndex, &UiGlobalTransform, &InheritedVisibility, &Button_, &Hover, &mut BackgroundColor)>, mut ui: ResMut<Ui>) {
    let real = win.iter().next().filter(|(_, c)| c.visible && c.grab_mode != bevy::window::CursorGrabMode::Locked).and_then(|(w, _)| w.cursor_position());
    let scale = cam.iter().next().and_then(|c| c.target_scaling_factor()).unwrap_or(1.0);
    let at = fake.and_then(|f| f.cursor).or(real).map(|p| p * scale);
    let hit = |n: &ComputedNode, t: &UiGlobalTransform, v: &InheritedVisibility| v.get() && at.is_some_and(|p| n.contains_point(*t, p));
    // Of several under the pointer, the one drawn last.
    let top = q.iter().filter(|(n, _, t, v, ..)| hit(n, t, v)).map(|(_, z, ..)| z.0).max();
    for (n, z, t, v, b, h, mut c) in &mut q {
        let on = hit(n, t, v) && Some(z.0) == top;
        if on && down.just_pressed(MouseButton::Left) { ui.clicks.push((b.0.clone(), b.1.clone())); }
        let want = if on { h.1 } else { h.0 };
        if c.0 != want { c.0 = want; }
    }
}

/// `12`, `"50%"`, `"auto"`, `"10vw"`.
fn val(v: LuaValue, what: &str) -> LuaResult<Val> {
    if let Some(n) = v.as_number().or(v.as_integer().map(|i| i as f64)) { return Ok(Val::Px(n as f32)); }
    if let LuaValue::String(s) = &v {
        let s = s.to_string_lossy();
        if s == "auto" { return Ok(Val::Auto); }
        for (suffix, f) in [("%", Val::Percent as fn(f32) -> Val), ("vw", Val::Vw), ("vh", Val::Vh), ("px", Val::Px)] {
            if let Some(n) = s.strip_suffix(suffix).and_then(|n| n.parse::<f32>().ok()) { return Ok(f(n)); }
        }
    }
    err(format!("{what}: sizes are pixels (12), \"50%\", \"10vw\", \"10vh\" or \"auto\", got {}", describe(&v)))
}

fn color(v: Vec4) -> Color {
    Color::LinearRgba(LinearRgba::new(v.x, v.y, v.z, v.w))
}

fn style(o: &Opts, what: &str, n: &mut Node, root: bool) -> LuaResult<()> {
    let v = |k: &str| -> LuaResult<Option<Val>> { o.get::<LuaValue>(k)?.map(|v| val(v, &format!("{what} {k}"))).transpose() };
    let sides = [v("left")?, v("right")?, v("top")?, v("bottom")?];
    if root || sides.iter().any(|s| s.is_some()) { n.position_type = PositionType::Absolute; }
    if let Some(x) = sides[0] { n.left = x; }
    if let Some(x) = sides[1] { n.right = x; }
    if let Some(x) = sides[2] { n.top = x; }
    if let Some(x) = sides[3] { n.bottom = x; }
    if let Some(x) = v("width")? { n.width = x; }
    if let Some(x) = v("height")? { n.height = x; }
    if let Some(x) = v("maxWidth")? { n.max_width = x; }
    if let Some(x) = v("padding")? { n.padding = UiRect::all(x); }
    if let Some(x) = v("margin")? { n.margin = UiRect::all(x); }
    if let Some(x) = v("gap")? { n.row_gap = x; n.column_gap = x; }
    if let Some(d) = o.s("dir")? { n.flex_direction = match d.as_str() { "row" => FlexDirection::Row, "column" => FlexDirection::Column, k => return err(unknown(&format!("{what} dir"), k, ["row", "column"].into_iter())) }; }
    if let Some(d) = o.s("align")? { n.align_items = match d.as_str() { "start" => AlignItems::FlexStart, "center" => AlignItems::Center, "end" => AlignItems::FlexEnd, "stretch" => AlignItems::Stretch, k => return err(unknown(&format!("{what} align"), k, ["start", "center", "end", "stretch"].into_iter())) }; }
    if let Some(d) = o.s("justify")? { n.justify_content = match d.as_str() { "start" => JustifyContent::FlexStart, "center" => JustifyContent::Center, "end" => JustifyContent::FlexEnd, "between" => JustifyContent::SpaceBetween, "around" => JustifyContent::SpaceAround, k => return err(unknown(&format!("{what} justify"), k, ["start", "center", "end", "between", "around"].into_iter())) }; }
    if let Some(b) = o.get::<bool>("wrap")? { n.flex_wrap = if b { FlexWrap::Wrap } else { FlexWrap::NoWrap }; }
    if let Some(b) = o.get::<bool>("clip")? && b { n.overflow = Overflow::clip(); }
    if let Some(r) = v("radius")? { n.border_radius = BorderRadius::all(r); }
    if let Some(b) = v("border")? { n.border = UiRect::all(b); }
    Ok(())
}

fn build(w: &mut World, screen: &str, t: LuaTable, parent: Option<Entity>) -> LuaResult<Entity> {
    let id = t.get::<Option<String>>("id")?;
    let what = format!("ui \"{screen}\"{}", id.as_ref().map(|i| format!(" #{i}")).unwrap_or_default());
    let o = Opts::new(Some(t.clone()), what.as_str());
    o.allow(&["id"]);
    let mut n = Node { flex_direction: FlexDirection::Column, ..default() };
    style(&o, &what, &mut n, false)?;
    let e = w.spawn_empty().id();
    if let Some(p) = parent { w.entity_mut(e).insert(ChildOf(p)); }
    let bg = o.get::<Col>("bg")?.map_or(Color::NONE, |c| color(c.0));
    let mut x = w.entity_mut(e);
    x.insert((Owned, BackgroundColor(bg), BorderColor::all(o.get::<Col>("borderColor")?.map_or(Color::NONE, |c| color(c.0)))));
    if let Some(b) = o.get::<bool>("visible")? && !b { x.insert(Visibility::Hidden); }
    if let Some(r) = o.get::<f32>("rotate")? { x.insert(UiTransform::from_rotation(Rot2::degrees(r))); }
    if let Some(s) = o.s("text")? {
        let size = o.f("size", 18.0)?;
        let face = match o.s("font")? { Some(n) => { let id = x.id(); let h = x.world_scope(|w| font(w, &n))?; x = w.entity_mut(id); h } None => Handle::default() };
        x.insert((Text::new(s), TextFont { font: face.into(), font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(o.get::<Col>("color")?.map_or(Color::WHITE, |c| color(c.0)))));
        if o.flag("shadow", false)? { x.insert(TextShadow { offset: Vec2::splat((size * 0.06).max(1.0)), color: Color::BLACK.with_alpha(0.7) }); }
        if let Some(a) = o.s("textAlign")? { x.insert(TextLayout::justify(match a.as_str() { "left" => Justify::Left, "center" => Justify::Center, "right" => Justify::Right, k => return err(unknown(&format!("{what} textAlign"), k, ["left", "center", "right"].into_iter())) })); }
    }
    o.allow(&["size", "color", "shadow", "textAlign", "font"]);
    let click = o.flag("button", false)?;
    if click {
        let Some(i) = &id else { return err(format!("{what}: a button needs an `id`; clicks arrive as world.on(\"ui\", function(screen, id) end)")) };
        x.insert((FocusPolicy::Block, Button_(screen.into(), i.clone()), Hover(bg, o.get::<Col>("hover")?.map_or(bg.lighter(0.1), |c| color(c.0)))));
    } else {
        x.insert(FocusPolicy::Pass);
    }
    o.allow(&["hover"]);
    let image = o.s("image")?;
    // A bar is a box with a fill sized by `value`.
    let value = o.get::<f32>("value")?;
    let fill = o.get::<Col>("fill")?.map_or(Color::WHITE, |c| color(c.0));
    x.insert(n);
    if let Some(i) = image {
        let h = crate::script::assets::texture(w, &i)?.albedo.ok_or_else(|| LuaError::runtime(format!("{what}: {i} has no albedo image")))?;
        w.entity_mut(e).insert(ImageNode::new(h));
    }
    if let Some(v) = value {
        let r = w.get::<Node>(e).map(|n| n.border_radius).unwrap_or_default();
        w.spawn((Owned, Fill, ChildOf(e), Node { width: Val::Percent(v.clamp(0.0, 1.0) * 100.0), height: Val::Percent(100.0), border_radius: r, ..default() }, BackgroundColor(fill)));
    }
    if let Some(i) = id { w.resource_mut::<Ui>().ids.insert((screen.into(), i), e); }
    if let Some(c) = o.get::<LuaTable>("children")? { for c in c.sequence_values::<LuaTable>() { build(w, screen, c?, Some(e))?; } }
    o.finish()?;
    Ok(e)
}

#[derive(Component)]
struct Fill;

pub fn set(w: &mut World, screen: &str, t: Option<LuaTable>) -> LuaResult<()> {
    let old = { let mut u = w.resource_mut::<Ui>(); u.ids.retain(|k, _| k.0 != screen); u.roots.remove(screen) };
    if let Some(e) = old && w.get_entity(e).is_ok() { w.despawn(e); }
    let Some(t) = t else { return Ok(()) };
    // The outer table may be one element or a list of them, laid over the whole screen.
    let root = w.spawn((Owned, Name::new(format!("ui {screen}")), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, FocusPolicy::Pass, Pickable::IGNORE)).id();
    // The engine's own screens lie over everything a game shows.
    if screen.starts_with("__") { w.entity_mut(root).insert(GlobalZIndex(1000)); }
    w.resource_mut::<Ui>().roots.insert(screen.into(), root);
    let r = if t.raw_len() > 0 { t.sequence_values::<LuaTable>().try_for_each(|c| build(w, screen, c?, Some(root)).map(|_| ())) } else { build(w, screen, t, Some(root)).map(|_| ()) };
    if r.is_err() { w.despawn(root); w.resource_mut::<Ui>().roots.remove(screen); }
    r
}

/// Changes one element without rebuilding the screen; cheap enough for every frame.
pub fn update(w: &mut World, screen: &str, id: &str, t: LuaTable) -> LuaResult<()> {
    let u = w.resource::<Ui>();
    let Some(e) = u.ids.get(&(screen.to_string(), id.to_string())).copied() else {
        let have: Vec<String> = u.ids.keys().filter(|k| k.0 == screen).map(|k| k.1.clone()).collect();
        return err(unknown(&format!("ui \"{screen}\" has no such id"), id, have.iter().map(|s| s.as_str())));
    };
    let what = format!("ui \"{screen}\" #{id}");
    let o = Opts::new(Some(t), what.as_str());
    if let Some(s) = o.s("text")? && let Some(mut x) = w.get_mut::<Text>(e) && x.0 != s { x.0 = s; }
    if let Some(c) = o.get::<Col>("color")? && let Some(mut x) = w.get_mut::<TextColor>(e) { x.0 = color(c.0); }
    if let Some(c) = o.get::<Col>("bg")? && let Some(mut x) = w.get_mut::<BackgroundColor>(e) { x.0 = color(c.0); }
    if let Some(v) = o.get::<bool>("visible")? { w.entity_mut(e).insert(if v { Visibility::Inherited } else { Visibility::Hidden }); }
    if let Some(r) = o.get::<f32>("rotate")? { w.entity_mut(e).insert(UiTransform::from_rotation(Rot2::degrees(r))); }
    if let Some(s) = o.get::<f32>("size")? && let Some(mut x) = w.get_mut::<TextFont>(e) { x.font_size = bevy::text::FontSize::Px(s); }
    let (v, f) = (o.get::<f32>("value")?, o.get::<Col>("fill")?);
    if v.is_some() || f.is_some() {
        let kids: Vec<Entity> = w.get::<Children>(e).map(|c| c.iter().collect()).unwrap_or_default();
        for k in kids.into_iter().filter(|k| w.get::<Fill>(*k).is_some()).collect::<Vec<_>>() {
            if let Some(v) = v { w.get_mut::<Node>(k).unwrap().width = Val::Percent(v.clamp(0.0, 1.0) * 100.0); }
            if let Some(f) = f { w.entity_mut(k).insert(BackgroundColor(color(f.0))); }
        }
    }
    if let Some(mut n) = w.get::<Node>(e).cloned() { let before = n.clone(); style(&o, &what, &mut n, false)?; if n != before { w.entity_mut(e).insert(n); } }
    o.finish()
}

pub fn reset(w: &mut World) {
    let mut u = w.resource_mut::<Ui>();
    let r: Vec<Entity> = u.roots.drain().map(|x| x.1).collect();
    u.ids.clear();
    u.clicks.clear();
    u.fonts.clear();
    for e in r { if w.get_entity(e).is_ok() { w.despawn(e); } }
}
