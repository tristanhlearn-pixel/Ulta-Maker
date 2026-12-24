//! Builds the engine app and drives it frame by frame when there is no window.
use crate::{env, logs, mat, script};
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::{RenderPlugin, render_resource::{PollType, TextureFormat}, renderer::RenderDevice, view::screenshot::{Screenshot, ScreenshotCaptured}};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{ExitCondition, PresentMode, WindowResolution};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Headless,
    Window,
}

/// Where the engine finds games and writes its caches.
#[derive(Resource, Clone)]
pub struct Root(pub PathBuf);

pub const TICK: f64 = 1.0 / 60.0;

/// Graphics settings. `ULTRA_LIMITS=low` pretends to be an older Mac, the strictest machine the engine
/// runs on, so that tests on any computer notice shaders it would refuse.
fn graphics() -> bevy::render::settings::WgpuSettings {
    use bevy::render::settings::{WgpuFeatures, WgpuLimits, WgpuSettings};
    let mut s = WgpuSettings::default();
    if std::env::var("ULTRA_LIMITS").as_deref() == Ok("low") {
        s.constrained_limits = Some(WgpuLimits { max_samplers_per_shader_stage: 16, max_sampled_textures_per_shader_stage: 128, ..WgpuLimits::unlimited() });
        s.disabled_features = Some(WgpuFeatures::TEXTURE_BINDING_ARRAY | WgpuFeatures::BUFFER_BINDING_ARRAY | WgpuFeatures::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING);
    }
    s
}

pub fn build(mode: Mode, root: &Path, title: &str) -> App {
    let mut app = App::new();
    let headless = mode == Mode::Headless;
    let window = Window { title: title.into(), resolution: WindowResolution::new(1600, 900), present_mode: PresentMode::AutoVsync, ..default() };
    let mut plugins = DefaultPlugins
        .set(WindowPlugin { primary_window: (!headless).then_some(window), exit_condition: if headless { ExitCondition::DontExit } else { ExitCondition::OnAllClosed }, ..default() })
        .set(RenderPlugin { render_creation: graphics().into(), ..default() })
        .set(bevy::log::LogPlugin { custom_layer: logs::layer, fmt_layer: |_| Some(Box::new(bevy::log::tracing_subscriber::fmt::Layer::default().without_time().with_writer(std::io::stderr))), filter: std::env::var("ULTRA_LOG").unwrap_or("error,ultra=warn".into()), ..default() })
        .set(AssetPlugin { file_path: root.display().to_string(), ..default() });
    if headless {
        plugins = plugins.disable::<bevy::winit::WinitPlugin>().disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    app.add_plugins(plugins).add_plugins((mat::UltraMaterialPlugin, env::plugin, crate::live::plugin, crate::sim::plugin, crate::post::plugin, crate::fx::plugin, crate::terrain::plugin, crate::audio::plugin, crate::ui::plugin, script::plugin)).init_resource::<crate::nav::Navs>().insert_resource(Root(root.into())).insert_resource(Time::<Fixed>::from_duration(Duration::from_secs_f64(TICK)));
    app.add_plugins((bevy::pbr::wireframe::WireframePlugin::default(), avian3d::prelude::PhysicsDebugPlugin));
    show_colliders(app.world_mut(), false);
    app.add_systems(PostUpdate, env::follow_camera.before(bevy::transform::TransformSystems::Propagate));
    app.world_mut().spawn((env::MainCamera, IsDefaultUiCamera, Name::new("Camera"), Camera3d {
        // The sky and other depth-reading effects can be switched on at any time, so the depth
        // buffer is always readable.
        depth_texture_usages: (bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING).into(),
        ..default()
    }, bevy::pbr::ScreenSpaceTransmission::default(), Projection::Perspective(PerspectiveProjection { fov: 60f32.to_radians(), near: 0.05, far: 20_000.0, ..default() }), Transform::from_xyz(0.0, 2.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y)));
    if headless {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO)).insert_resource(crate::terrain::Blocking);
    }
    app
}

/// Draws collision shapes over the scene.
pub fn show_colliders(w: &mut World, on: bool) {
    w.resource_mut::<GizmoConfigStore>().config_mut::<avian3d::prelude::PhysicsGizmos>().0.enabled = on;
}

#[derive(Component)]
struct Loading;

/// Where `world.save` keeps its files.
#[derive(Resource, Clone)]
pub struct Saves(pub std::path::PathBuf);

/// Runs an exported game. It has no console, so problems go to a log beside its saves.
pub fn run_bundle(b: crate::home::Bundle) {
    crate::gi::FINISHED.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = std::fs::create_dir_all(&b.saves);
    let log = b.saves.join("log.txt");
    let _ = std::fs::write(&log, "");
    let hook = log.clone();
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { note(&hook, &i.to_string()); old(i); }));
    // Checks an export on a machine without a screen: draws the first second of the game to a file.
    if let Some(f) = std::env::var_os("ULTRA_SHOT") {
        let r = crate::agent::Session::new(&b.root).run("exec", serde_json::json!({"game": b.game, "code": "return world.scene()", "run": 1.0, "shot": true}));
        println!("{}", r.text);
        let ok = !r.error && !r.text.contains("ERROR") && r.images.first().is_some_and(|i| std::fs::write(f, i).is_ok());
        std::process::exit(!ok as i32);
    }
    start(&b.root, b.game, None, Some((b.saves, log)));
}

fn note(f: &Path, line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::File::options().append(true).create(true).open(f) { let _ = writeln!(f, "{line}"); }
}

/// Plays a game in a window.
pub fn run_window(root: &Path, game: Option<String>, scene: Option<String>) {
    let games = crate::agent::games(root);
    let Some(game) = game.or_else(|| (games.len() == 1).then(|| games[0].clone())) else {
        eprintln!("which game? {}", games.join(", "));
        std::process::exit(2);
    };
    start(root, game, scene, None);
}

/// Opens the application: the start page, or one game in the editor.
pub fn run_studio(root: &Path, game: Option<String>, scene: Option<String>) {
    if let Some(g) = &game && !root.join("games").join(g).join("game.luau").is_file() {
        eprintln!("which game? {}", crate::agent::games(root).join(", "));
        std::process::exit(2);
    }
    let mut app = build(Mode::Window, root, "Ultra Maker");
    crate::studio::install(&mut app, root, game, scene);
    app.run();
}

fn start(root: &Path, game: String, scene: Option<String>, bundle: Option<(std::path::PathBuf, std::path::PathBuf)>) {
    let mut app = build(Mode::Window, root, &game);
    // Building a level can take a while the first time, so the window says so before it starts.
    let title = game.to_uppercase();
    app.add_systems(Startup, move |mut c: Commands| {
        c.spawn((Loading, Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, row_gap: px(14), ..default() }, BackgroundColor(Color::BLACK), GlobalZIndex(i32::MAX)))
            .with_children(|p| {
                p.spawn((Text::new(title.clone()), TextFont { font_size: FontSize::Px(44.0), ..default() }, TextColor(Color::srgb(0.9, 0.9, 0.88))));
                p.spawn((Text::new("Loading. The first start builds everything and takes longest."), TextFont { font_size: FontSize::Px(17.0), ..default() }, TextColor(Color::srgb(0.55, 0.55, 0.53))));
            });
    });
    app.add_systems(Last, move |w: &mut World, mut frame: Local<u32>| {
        *frame += 1;
        // A few frames get the text onto the screen.
        if *frame == 6 {
            if let Err(e) = script::load_game(w, &game, scene.as_deref()) {
                logs::push("error", e);
            }
            // The seconds spent loading are not part of the game.
            w.resource_mut::<Time<Real>>().update();
        } else if *frame == 9 {
            let old: Vec<Entity> = w.query_filtered::<Entity, With<Loading>>().iter(w).collect();
            old.into_iter().for_each(|e| { w.despawn(e); });
        }
    });
    let log = bundle.map(|(saves, log)| { app.insert_resource(Saves(saves)); log });
    app.add_systems(Last, move || {
        for l in logs::drain() {
            if let Some(f) = &log { note(f, &format!("{} {}", l.level, l.text)); }
            eprintln!("{} {}", l.level, l.text);
        }
    });
    app.run();
}

/// A headless engine stepped by its owner.
pub struct Engine {
    pub app: App,
    size: UVec2,
    target: Handle<Image>,
    drawing: bool,
}

impl Engine {
    pub fn new(root: &Path) -> Self {
        let mut app = build(Mode::Headless, root, "");
        app.finish();
        app.cleanup();
        let mut e = Engine { app, size: UVec2::ZERO, target: Handle::default(), drawing: true };
        e.resize(uvec2(960, 540));
        e.set_rendering(false);
        e.frame(0.0);
        e
    }

    pub fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    fn camera(&mut self) -> Entity {
        self.world().query_filtered::<Entity, With<env::MainCamera>>().single(self.app.world()).expect("main camera")
    }

    pub fn resize(&mut self, size: UVec2) {
        let size = size.clamp(uvec2(16, 16), uvec2(3840, 2160));
        if size == self.size {
            return;
        }
        self.size = size;
        let mut im = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
        // Kept in the main world too: the camera reads its size from there.
        im.asset_usage = bevy::asset::RenderAssetUsages::default();
        let next = self.world().resource_mut::<Assets<Image>>().add(im);
        if self.drawing {
            // The camera must never point at a picture the GPU does not have yet: for that frame it
            // would not be drawn at all, which some of the renderer's sky code cannot cope with.
            self.frame(0.0);
        }
        self.target = next;
        let (cam, target) = (self.camera(), self.target.clone());
        self.world().entity_mut(cam).insert(RenderTarget::Image(target.into()));
    }

    fn compiling(&self) -> bool {
        self.app.get_sub_app(bevy::render::RenderApp).and_then(|a| a.world().get_resource::<bevy::render::render_resource::PipelineCache>()).is_some_and(|c| c.waiting_pipelines().next().is_some())
    }

    /// Asset changes are announced for two frames only, so the renderer must see them promptly.
    fn assets_changed(&mut self) -> bool {
        let w = self.app.world();
        fn any<T: Asset>(w: &World) -> bool {
            w.get_resource::<Messages<AssetEvent<T>>>().is_some_and(|m| !m.is_empty())
        }
        any::<Mesh>(w) || any::<Image>(w) || any::<Shader>(w) || any::<mat::SolidMat>(w) || any::<mat::WarpMat>(w) || any::<crate::fx::FxMat>(w) || any::<bevy::render::storage::ShaderBuffer>(w) || any::<StandardMaterial>(w) || any::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>(w)
    }

    pub fn set_rendering(&mut self, on: bool) {
        self.drawing = on;
        let cam = self.camera();
        self.world().get_mut::<Camera>(cam).unwrap().is_active = on;
        env::sky_probe(self.world(), cam);
    }

    /// Advances the whole engine by `dt` seconds.
    pub fn frame(&mut self, dt: f64) {
        self.world().insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(dt)));
        let t = std::time::Instant::now();
        if self.drawing || self.assets_changed() {
            self.app.update();
        } else {
            // Nothing is being captured, so only the game itself runs. Component removals stay
            // queued (no `clear_trackers`) until the renderer next catches up.
            self.app.main_mut().run_default_schedule();
        }
        if let Some(d) = self.world().get_resource::<RenderDevice>() {
            let _ = d.wgpu_device().poll(PollType::Wait { submission_index: None, timeout: None });
        }
        if std::env::var_os("ULTRA_TIMING").is_some() {
            eprintln!("frame {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
        }
    }

    /// Renders the current view. `settle` extra frames let temporal effects converge.
    pub fn capture(&mut self, size: UVec2, settle: u32) -> Result<image::RgbaImage, String> {
        // Shaders compile on worker threads; nothing may be missing from the picture. Until they are
        // ready, frames are drawn tiny so that drawing does not compete with compiling.
        self.resize(uvec2(64, 36));
        self.set_rendering(true);
        self.frame(0.0);
        let start = std::time::Instant::now();
        // Work queued while drawing only shows up as pending a frame later, hence two quiet frames.
        let mut quiet = 0;
        while quiet < 2 && start.elapsed() < Duration::from_secs(400) {
            if self.compiling() {
                quiet = 0;
                std::thread::sleep(Duration::from_millis(4));
            } else {
                quiet += 1;
            }
            self.frame(0.0);
        }
        self.resize(size);
        // Pixel-size dependent passes may still need a pipeline or two.
        self.frame(0.0);
        while self.compiling() && start.elapsed() < Duration::from_secs(400) {
            std::thread::sleep(Duration::from_millis(4));
            self.frame(0.0);
        }
        if self.world().resource::<env::EnvState>().env.gi {
            crate::live::settle(self.world());
            // One frame to hand the light to the graphics card.
            self.frame(0.0);
        }
        for _ in 0..settle {
            self.frame(0.0);
        }
        let slot: Arc<Mutex<Option<Image>>> = default();
        let s = slot.clone();
        let target = self.target.clone();
        self.world().spawn(Screenshot::image(target)).observe(move |c: On<ScreenshotCaptured>| *s.lock().unwrap() = Some(c.image.clone()));
        let mut got = None;
        for _ in 0..12 {
            self.frame(0.0);
            got = slot.lock().unwrap().take();
            if got.is_some() {
                break;
            }
        }
        self.set_rendering(false);
        let im = got.ok_or("the renderer did not return a frame")?;
        im.try_into_dynamic().map(|d| d.to_rgba8()).map_err(|e| format!("could not read the frame: {e}"))
    }
}
