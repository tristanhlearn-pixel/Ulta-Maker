//! Builds the engine app and drives it frame by frame when there is no window.
use crate::{env, logs, mat};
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

pub fn build(mode: Mode, root: &Path, title: &str) -> App {
    let mut app = App::new();
    let headless = mode == Mode::Headless;
    let window = Window { title: title.into(), resolution: WindowResolution::new(1600, 900), present_mode: PresentMode::AutoVsync, ..default() };
    let mut plugins = DefaultPlugins
        .set(WindowPlugin { primary_window: (!headless).then_some(window), exit_condition: if headless { ExitCondition::DontExit } else { ExitCondition::OnAllClosed }, ..default() })
        .set(RenderPlugin { synchronous_pipeline_compilation: headless, ..default() })
        .set(bevy::log::LogPlugin { custom_layer: logs::layer, fmt_layer: |_| Some(Box::new(bevy::log::tracing_subscriber::fmt::Layer::default().without_time().with_writer(std::io::stderr))), filter: std::env::var("ULTRA_LOG").unwrap_or("error,ultra=warn".into()), ..default() })
        .set(AssetPlugin { file_path: root.display().to_string(), ..default() });
    if headless {
        plugins = plugins.disable::<bevy::winit::WinitPlugin>().disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    app.add_plugins(plugins).add_plugins((mat::UltraMaterialPlugin, env::plugin)).insert_resource(Root(root.into())).insert_resource(Time::<Fixed>::from_duration(Duration::from_secs_f64(TICK)));
    app.add_systems(PostUpdate, env::follow_camera.before(bevy::transform::TransformSystems::Propagate));
    app.world_mut().spawn((env::MainCamera, Name::new("Camera"), Camera3d::default(), Projection::Perspective(PerspectiveProjection { fov: 60f32.to_radians(), near: 0.05, far: 20_000.0, ..default() }), Transform::from_xyz(0.0, 2.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y)));
    if headless {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }
    app
}

/// A headless engine stepped by its owner.
pub struct Engine {
    pub app: App,
    size: UVec2,
    target: Handle<Image>,
}

impl Engine {
    pub fn new(root: &Path) -> Self {
        let mut app = build(Mode::Headless, root, "");
        app.finish();
        app.cleanup();
        let mut e = Engine { app, size: UVec2::ZERO, target: Handle::default() };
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
        im.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
        self.target = self.world().resource_mut::<Assets<Image>>().add(im);
        let (cam, target) = (self.camera(), self.target.clone());
        self.world().entity_mut(cam).insert(RenderTarget::Image(target.into()));
    }

    pub fn set_rendering(&mut self, on: bool) {
        let cam = self.camera();
        self.world().get_mut::<Camera>(cam).unwrap().is_active = on;
    }

    /// Advances the whole engine by `dt` seconds.
    pub fn frame(&mut self, dt: f64) {
        self.world().insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(dt)));
        self.app.update();
        if let Some(d) = self.world().get_resource::<RenderDevice>() {
            let _ = d.wgpu_device().poll(PollType::Wait { submission_index: None, timeout: None });
        }
    }

    /// Renders the current view. `settle` extra frames let temporal effects converge.
    pub fn capture(&mut self, size: UVec2, settle: u32) -> Result<image::RgbaImage, String> {
        self.resize(size);
        self.set_rendering(true);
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
