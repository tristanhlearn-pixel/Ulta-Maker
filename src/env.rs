//! Everything that surrounds the scene: sky, sun, fog, exposure and the camera's image pipeline.
use crate::gpu::{self, Bind};
use crate::tex::{NOISE, swizzle};
use bevy::anti_alias::{contrast_adaptive_sharpening::ContrastAdaptiveSharpening, fxaa::Fxaa, smaa::Smaa, taa::TemporalAntiAliasing};
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, FogVolume, ShadowFilteringMethod, Skybox, SunDisk, VolumetricFog, VolumetricLight, atmosphere::ScatteringMedium};
use bevy::pbr::{AtmosphereSettings, ContactShadows, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ScreenSpaceReflections};
use bevy::post_process::{auto_exposure::AutoExposure, bloom::Bloom, dof::{DepthOfField, DepthOfFieldMode}, effect_stack::{ChromaticAberration, LensDistortion, Vignette}, motion_blur::MotionBlur};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use bevy::render::view::{ColorGrading, ColorGradingGlobal};

/// Neutral exposure. Everything in scripts is relative to it: sun intensity 1 is clear daylight and
/// emissive 1 is display white.
pub const EV: f32 = 14.35;
pub const SUN_LUX: f32 = 130_000.0;
/// Luminance that reads as 1.0 at neutral exposure.
pub fn white() -> f32 {
    1.2 * 2f32.powf(EV)
}
/// Bevy's lumens for a light that matches a full sun at one metre.
pub const LIGHT_LUMENS: f32 = SUN_LUX * 4.0 * std::f32::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub enum SkyKind {
    /// Physically based scattering; the sky follows the sun automatically.
    Atmosphere,
    /// Gradient, clouds and stars, or custom WGSL, baked to a cubemap.
    Painted,
    Color(Vec3),
}

/// A photographed sky all around, and how it is hung up.
#[derive(Clone, Debug)]
pub struct Photo {
    pub path: String,
    pub image: crate::tex::RawImage,
    /// Degrees it is turned, and how bright it is.
    pub turn: f32,
    pub bright: f32,
}

#[derive(Clone, Debug)]
pub struct Env {
    pub photo: Option<Photo>,
    pub sky: SkyKind,
    pub top: Vec3,
    pub horizon: Vec3,
    pub ground: Vec3,
    pub sky_code: String,
    pub sky_functions: String,
    pub sky_uniforms: Vec<(String, Vec4, u8)>,
    pub sky_size: u32,
    pub cloud_cover: f32,
    pub cloud_scale: f32,
    pub cloud_offset: Vec2,
    pub cloud_color: Vec3,
    pub stars: f32,
    pub sun_elevation: f32,
    pub sun_azimuth: f32,
    pub sun_color: Vec3,
    pub sun_intensity: f32,
    pub sun_shadows: bool,
    pub sun_soft: f32,
    pub shadow_distance: f32,
    pub shadow_cascades: u32,
    pub shadow_size: u32,
    pub ambient: f32,
    pub ambient_color: Vec3,
    pub ambient_flat: f32,
    pub fog_density: f32,
    /// Weather on every surface, 0 to 1: water on it, snow on it, drops falling into the puddles.
    /// How much of the sky heavy clouds cover, 0 to 1, and how dark they are. Dims the sun and greys the sky.
    pub overcast: f32,
    pub storm: f32,
    /// A lightning flash, coming from where the sun is. Too short for live light to take part.
    pub flash: f32,
    pub wet: f32,
    pub snow: f32,
    pub rain: f32,
    pub fog_color: Option<Vec3>,
    pub fog_sun: f32,
    pub volumetric: f32,
    pub volumetric_steps: u32,
    /// Light shafts inside placed fog boxes, without fog everywhere.
    pub shafts: bool,
    pub exposure: f32,
    pub auto_exposure: Option<(f32, f32, f32)>,
    pub tonemap: Tonemapping,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub tint: f32,
    pub lift: Vec3,
    pub gain: Vec3,
    pub grain: f32,
    pub bloom: f32,
    pub bloom_threshold: f32,
    pub ao: f32,
    pub ao_radius: f32,
    pub ssr: bool,
    pub contact_shadows: bool,
    /// Bounced light in real time.
    pub gi: bool,
    /// Distance between the points that hold it, near the camera.
    pub gi_cell: f32,
    pub gi_boost: f32,
    pub dof: Option<(f32, f32)>,
    pub motion_blur: f32,
    pub vignette: f32,
    pub chroma: f32,
    pub distortion: f32,
    pub sharpen: f32,
    pub aa: Aa,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aa {
    None,
    Fxaa,
    Smaa,
    Taa,
    Msaa,
}

impl Default for Env {
    fn default() -> Self {
        Env {
            photo: None, sky: SkyKind::Painted, top: vec3(0.10, 0.27, 0.62), horizon: vec3(0.55, 0.70, 0.86), ground: vec3(0.16, 0.15, 0.14), sky_code: String::new(), sky_functions: String::new(), sky_uniforms: vec![], sky_size: 512,
            cloud_cover: 0.0, cloud_scale: 1.0, cloud_offset: Vec2::ZERO, cloud_color: Vec3::ONE, stars: 0.0,
            sun_elevation: 45.0, sun_azimuth: 35.0, sun_color: vec3(1.0, 0.95, 0.87), sun_intensity: 1.0, sun_shadows: true, sun_soft: 0.0, shadow_distance: 150.0, shadow_cascades: 4, shadow_size: 2048,
            ambient: 0.8, ambient_color: Vec3::ONE, ambient_flat: 0.0, fog_density: 0.0, fog_color: None, fog_sun: 0.6, volumetric: 0.0, volumetric_steps: 48, shafts: false, exposure: 0.0, auto_exposure: None,
            tonemap: Tonemapping::AcesFitted, contrast: 1.12, saturation: 1.08, temperature: 0.0, tint: 0.0, lift: Vec3::ZERO, gain: Vec3::ONE, grain: 0.0,
            overcast: 0.0, storm: 0.0, flash: 0.0, wet: 0.0, snow: 0.0, rain: 0.0, bloom: 0.12, bloom_threshold: 0.0, ao: 1.0, ao_radius: 0.6, ssr: false, contact_shadows: true, gi: true, gi_cell: 1.0, gi_boost: 1.0, dof: None, motion_blur: 0.0, vignette: 0.0, chroma: 0.0, distortion: 0.0, sharpen: 0.0, aa: Aa::Taa,
        }
    }
}

impl Env {
    /// The sun's strength below the clouds. The painted sky takes it in few `steps`, as it is made anew for each.
    pub fn sunlight(&self, steps: f32) -> f32 {
        let step = |x: f32| (x.clamp(0.0, 1.0) * steps).round() / steps;
        self.sun_intensity * (1.0 - step(self.overcast) * (0.72 + 0.22 * step(self.storm)))
    }
    /// With the colours the sky has below them.
    pub fn under_clouds(&self) -> Env {
        let step = |x: f32| (x.clamp(0.0, 1.0) * 8.0).round() / 8.0;
        let (k, dark) = (step(self.overcast) * 0.85, 1.0 - step(self.storm) * 0.3);
        let mut e = self.clone();
        if k == 0.0 { return e; }
        let light = |c: Vec3| c.dot(vec3(0.2126, 0.7152, 0.0722));
        // All of it takes on the light of the horizon, a little bluish.
        let grey = vec3(0.93, 0.98, 1.05) * (light(self.top) * 0.4 + light(self.horizon) * 0.6) * dark;
        e.top = self.top.lerp(grey * 0.85, k);
        e.horizon = self.horizon.lerp(grey, k);
        e.fog_color = self.fog_color.map(|c| c.lerp(grey.normalize_or_zero() * c.length() * dark, k));
        e
    }
    /// Unit vector from the ground toward the sun.
    pub fn sun_dir(&self) -> Vec3 {
        let (e, a) = (self.sun_elevation.to_radians(), self.sun_azimuth.to_radians());
        vec3(e.cos() * a.sin(), e.sin(), -e.cos() * a.cos())
    }
}

/// The active environment. Set `dirty` after editing it.
#[derive(Resource, Default)]
pub struct EnvState {
    pub env: Env,
    pub dirty: bool,
    /// Skips effects that need many frames to settle, for quick looks on software renderers.
    pub fast: bool,
    /// The player's choice: 1 low, 2 medium, 3 as the game was made, 4 ultra. 0 counts as 3.
    pub quality: u8,
    /// The player's choice of edge smoothing; 0 leaves it to the game.
    pub smoothing: u8,
    sky_key: u64,
}

#[derive(Component)]
pub struct Sun;
#[derive(Component)]
struct SkyPart;
/// The camera the game is seen through.
#[derive(Component)]
pub struct MainCamera;

pub fn plugin(app: &mut App) {
    app.init_resource::<EnvState>().insert_resource(GlobalAmbientLight::NONE).insert_resource(ClearColor(Color::BLACK)).add_systems(PostUpdate, apply.before(bevy::transform::TransformSystems::Propagate));
}

/// Half-float RGBA pixels of the painted sky, six faces.
fn sky_raw(world: &mut World, e: &Env, n: u32) -> Result<Vec<u8>, String> {
    let user: String = e.sky_uniforms.iter().enumerate().map(|(i, (n, _, c))| format!("    let {n} = K.user[{i}]{};\n", swizzle(*c))).collect();
    let src = include_str!("shaders/sky.wgsl").replace("//@NOISE", NOISE).replace("//@FUNCTIONS", &e.sky_functions).replace("//@UNIFORMS", &user).replace("//@CODE", &e.sky_code);
    let mut k: Vec<[f32; 4]> = vec![
        e.sun_dir().extend(0.0).to_array(),
        (e.sun_color * e.sunlight(8.0)).extend(1.0).to_array(),
        e.top.extend(1.0).to_array(),
        e.horizon.extend(1.0).to_array(),
        e.ground.extend(1.0).to_array(),
        [e.cloud_cover, e.cloud_scale, e.cloud_offset.x, e.cloud_offset.y],
        e.cloud_color.extend(1.0).to_array(),
        [e.stars, if e.sun_intensity > 0.0 { 1.0 } else { 0.0 }, 1.0, n as f32],
    ];
    let mut src = src;
    if let Some(p) = &e.photo {
        // The sun shines by itself, so the one in the picture must not light the scene a second time.
        k[5] = [p.image.size.x as f32, p.image.size.y as f32, p.turn.to_radians(), p.bright * (e.sunlight(8.0) / e.sun_intensity.max(0.001)).clamp(0.05, 1.0)];
        k[6] = [if e.sun_intensity > 0.0 { 12.0 } else { 400.0 }, 0.0, 0.0, 0.0];
        src = src.replace("//@PHOTO", "@group(0) @binding(2) var<storage, read> photo: array<vec4<f32>>;").replace("var c = base_sky(dir);", "var c = photo_sky(dir);").replace("//@LOOK", include_str!("shaders/photo.wgsl"));
    }
    k.extend((0..16).map(|i| e.sky_uniforms.get(i).map_or([0.0; 4], |u| u.1.to_array())));
    let mut binds = vec![Bind::Uniform(bytemuck::cast_slice(&k)), Bind::Out((n * n * 6 * 8) as u64)];
    if let Some(p) = &e.photo { binds.push(Bind::Storage(bytemuck::cast_slice(&p.image.data))); }
    Ok(gpu::run(world, &src, &binds, [n.div_ceil(8), n.div_ceil(8), 6])?.remove(0))
}

/// The same pixels as linear colours, for the light baker.
pub fn sky_pixels(world: &mut World, e: &Env, n: u32) -> Result<(Vec<Vec3>, usize), String> {
    let raw = sky_raw(world, e, n)?;
    let h = |c: &[u8], i: usize| crate::ibl::unhalf(u16::from_le_bytes([c[i], c[i + 1]]));
    Ok((raw.chunks_exact(8).map(|c| vec3(h(c, 0), h(c, 2), h(c, 4))).collect(), n as usize))
}

/// The sky as `(visible cubemap, lighting)`.
pub fn bake_sky(world: &mut World, e: &Env, n: u32) -> Result<(Handle<Image>, EnvironmentMapLight), String> {
    let raw = sky_raw(world, e, n)?;
    let (diffuse, specular) = crate::ibl::filter(&raw, n as usize);
    let mut im = Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 6 }, TextureDimension::D2, raw, TextureFormat::Rgba16Float, bevy::asset::RenderAssetUsages::RENDER_WORLD);
    im.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    im.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
    let mut a = world.resource_mut::<Assets<Image>>();
    let light = EnvironmentMapLight { diffuse_map: a.add(diffuse), specular_map: a.add(specular), intensity: white() * e.ambient, ..default() };
    Ok((a.add(im), light))
}

/// Lights the scene from the physical sky. Bevy's code for this fails if the renderer runs while the
/// camera is switched off, so the probe exists only while the camera is on.
pub fn sky_probe(w: &mut World, cam: Entity) {
    let on = w.get::<Camera>(cam).is_some_and(|c| c.is_active) && w.get::<AtmosphereSettings>(cam).is_some();
    let has = w.get::<AtmosphereEnvironmentMapLight>(cam).is_some();
    if on && !has {
        let intensity = w.resource::<EnvState>().env.ambient;
        w.entity_mut(cam).insert(AtmosphereEnvironmentMapLight { intensity, ..default() });
    } else if has && !on {
        w.entity_mut(cam).remove::<AtmosphereEnvironmentMapLight>();
    }
}

/// Trades detail for speed. Colours, light and mood stay as the game set them.
fn at_quality(mut e: Env, q: u8) -> Env {
    match q {
        1 => {
            (e.ao, e.gi) = (0.0, false);
            (e.contact_shadows, e.ssr, e.dof, e.motion_blur, e.sun_soft) = (false, false, None, 0.0, 0.0);
            e.shadow_size = (e.shadow_size / 2).clamp(512, 1024);
            e.shadow_cascades = e.shadow_cascades.min(2);
            e.shadow_distance *= 0.6;
            e.volumetric_steps = (e.volumetric_steps / 3).max(12);
            if e.aa == Aa::Taa || e.aa == Aa::Smaa { e.aa = Aa::Fxaa; }
        }
        2 => {
            (e.contact_shadows, e.sun_soft) = (false, 0.0);
            e.shadow_size = (e.shadow_size / 2).max(1024);
            e.shadow_cascades = e.shadow_cascades.min(3);
            e.volumetric_steps = (e.volumetric_steps / 2).max(16);
        }
        4 => {
            e.shadow_size = (e.shadow_size * 2).min(8192);
            e.shadow_distance *= 1.4;
            e.shadow_cascades = 4;
            e.volumetric_steps = e.volumetric_steps * 3 / 2;
        }
        _ => {}
    }
    e
}

/// Pushes the environment onto the sun, sky and camera.
fn apply(world: &mut World) {
    let new_cam = world.query_filtered::<Entity, Added<MainCamera>>().iter(world).next().is_some();
    if !world.resource::<EnvState>().dirty && !new_cam {
        return;
    }
    let (e, fast) = {
        let mut s = world.resource_mut::<EnvState>();
        s.dirty = false;
        let mut e = at_quality(s.env.under_clouds(), s.quality);
        match s.smoothing { 1 => e.aa = Aa::None, 2 => e.aa = Aa::Fxaa, 3 => e.aa = Aa::Smaa, 4 => e.aa = Aa::Msaa, 5 => e.aa = Aa::Taa, _ => {} }
        (e, s.fast)
    };
    let Ok(cam) = world.query_filtered::<Entity, With<MainCamera>>().single(world) else { return };
    let sun = match world.query_filtered::<Entity, With<Sun>>().iter(world).next() {
        Some(s) => s,
        None => world.spawn((Sun, Name::new("Sun"), Transform::default(), Visibility::default())).id(),
    };
    let dir = e.sun_dir();
    let up = if dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y };
    let mut s = world.entity_mut(sun);
    s.insert((
        DirectionalLight {
            color: Color::linear_rgb(e.sun_color.x, e.sun_color.y, e.sun_color.z),
            illuminance: SUN_LUX * (e.sunlight(255.0) + e.flash) * if e.sky == SkyKind::Atmosphere { 1.0 } else { smooth(-0.05, 0.05, dir.y) },
            shadow_maps_enabled: e.sun_shadows,
            contact_shadows_enabled: e.contact_shadows && !fast,
            soft_shadow_size: (e.sun_soft > 0.0).then_some(e.sun_soft),
            ..default()
        },
        Transform::from_translation(dir * 100.0).looking_at(Vec3::ZERO, up),
        CascadeShadowConfigBuilder { num_cascades: e.shadow_cascades.clamp(1, 4) as usize, minimum_distance: 0.1, maximum_distance: e.shadow_distance, first_cascade_far_bound: (e.shadow_distance * 0.06).clamp(2.0, 30.0), overlap_proportion: 0.2 }.build(),
        SunDisk::EARTH,
    ));
    if e.volumetric > 0.0 || e.shafts { s.insert(VolumetricLight); } else { s.remove::<VolumetricLight>(); }
    world.insert_resource(bevy::light::DirectionalLightShadowMap { size: e.shadow_size.clamp(256, 8192).next_power_of_two() as usize });

    // Sky
    let key = gpu::hash(format!("{:?}", (&e.sky, e.top, e.horizon, e.ground, &e.sky_code, &e.sky_functions, &e.sky_uniforms, e.sky_size, (e.cloud_cover, e.cloud_scale, e.cloud_offset, e.cloud_color, e.stars), dir, e.sun_color, (e.sunlight(8.0), e.photo.as_ref().map(|p| (&p.path, p.turn, p.bright, std::sync::Arc::as_ptr(&p.image.data) as usize))))));
    let changed = world.resource::<EnvState>().sky_key != key || new_cam;
    world.resource_mut::<EnvState>().sky_key = key;
    if changed {
        let old: Vec<Entity> = world.query_filtered::<Entity, With<SkyPart>>().iter(world).collect();
        old.into_iter().for_each(|x| { world.despawn(x); });
        let mut c = world.entity_mut(cam);
        c.remove::<(Skybox, EnvironmentMapLight, AtmosphereSettings, AtmosphereEnvironmentMapLight)>();
        c.insert(Camera { clear_color: ClearColorConfig::Default, ..c.get::<Camera>().cloned().unwrap_or_default() });
        match &e.sky {
            SkyKind::Atmosphere => {
                let medium = world.resource_mut::<Assets<ScatteringMedium>>().add(ScatteringMedium::earth(256, 256));
                world.spawn((SkyPart, Atmosphere::earth(medium)));
                world.entity_mut(cam).insert(AtmosphereSettings::default());
                sky_probe(world, cam);
            }
            SkyKind::Painted => match bake_sky(world, &e, e.sky_size.clamp(16, 2048).next_power_of_two()) {
                Ok((h, light)) => { world.entity_mut(cam).insert((Skybox { image: Some(h), brightness: white(), ..default() }, light)); }
                Err(m) => error!("sky code: {m}"),
            },
            SkyKind::Color(c) => {
                let flat = Env { top: *c, horizon: *c, ground: *c, sun_intensity: 0.0, cloud_cover: 0.0, stars: 0.0, sky_code: String::new(), ..e.clone() };
                if let Ok((_, light)) = bake_sky(world, &flat, 16) {
                    world.entity_mut(cam).insert(light);
                }
                let mut q = world.entity_mut(cam);
                let mut camera = q.get_mut::<Camera>().unwrap();
                camera.clear_color = ClearColorConfig::Custom(Color::linear_rgb(c.x, c.y, c.z));
            }
        }
    } else {
        let mut c = world.entity_mut(cam);
        if let Some(mut g) = c.get_mut::<EnvironmentMapLight>() { g.intensity = white() * e.ambient; }
        if let Some(mut g) = c.get_mut::<AtmosphereEnvironmentMapLight>() { g.intensity = e.ambient; }
    }
    // The alpha of the ambient light is used by nobody, and every material gets it: it carries the weather.
    if e.wet + e.snow + e.rain > 0.0 { crate::mat::set_weather(world, true); }
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round();
    let flat = e.ambient_color * e.ambient_flat * white();
    world.insert_resource(GlobalAmbientLight { color: Color::linear_rgba(flat.x, flat.y, flat.z, byte(e.wet) * 65536.0 + byte(e.snow) * 256.0 + byte(e.rain)), brightness: 1.0, affects_lightmapped_meshes: true });

    // Volumetric fog fills a box that follows the camera.
    let vols: Vec<Entity> = world.query_filtered::<Entity, (With<FogVolume>, With<FollowCamera>)>().iter(world).collect();
    vols.into_iter().for_each(|x| { world.despawn(x); });
    if e.volumetric > 0.0 {
        let c = e.fog_color.unwrap_or(e.horizon);
        world.spawn((FogVolume { fog_color: Color::linear_rgb(c.x, c.y, c.z), density_factor: e.volumetric, scattering: 0.3, absorption: 0.05, ..default() }, Transform::from_scale(Vec3::splat(e.shadow_distance.min(200.0))), FollowCamera));
    }

    let mut c = world.entity_mut(cam);
    c.insert((
        Hdr,
        // A real sunset is many times darker than noon; ease the camera open as eyes would.
        Exposure { ev100: EV - e.exposure - if e.sky == SkyKind::Atmosphere { 3.0 * (1.0 - smooth(-4.0, 24.0, e.sun_elevation)) } else { 0.0 } },
        e.tonemap,
        DebandDither::Enabled,
        ShadowFilteringMethod::Gaussian,
        ColorGrading { global: ColorGradingGlobal { temperature: e.temperature, tint: e.tint, ..default() }, ..default() },
        DepthPrepass,
        NormalPrepass,
        // The graphics card skips whatever is hidden behind something else.
        bevy::render::occlusion_culling::OcclusionCulling,
    ));
    macro_rules! toggle {
        ($on:expr, $c:expr, $t:ty) => { if $on { c.insert($c); } else { c.remove::<$t>(); } };
    }
    toggle!(e.bloom > 0.0, Bloom { intensity: e.bloom, prefilter: bevy::post_process::bloom::BloomPrefilter { threshold: e.bloom_threshold, threshold_softness: 0.4 }, ..Bloom::NATURAL }, Bloom);
    let ao = e.ao > 0.0 && e.aa != Aa::Msaa;
    toggle!(ao, ScreenSpaceAmbientOcclusion { quality_level: if fast { ScreenSpaceAmbientOcclusionQualityLevel::Medium } else { ScreenSpaceAmbientOcclusionQualityLevel::High }, radius: e.ao_radius, ..default() }, ScreenSpaceAmbientOcclusion);
    toggle!(e.contact_shadows && !fast, ContactShadows::default(), ContactShadows);
    toggle!(e.ssr, ScreenSpaceReflections::default(), ScreenSpaceReflections);
    toggle!(e.auto_exposure.is_some(), { let (lo, hi, s) = e.auto_exposure.unwrap(); AutoExposure { range: lo..=hi, speed_brighten: s, speed_darken: s, ..default() } }, AutoExposure);
    toggle!(e.dof.is_some(), { let (d, f) = e.dof.unwrap(); DepthOfField { mode: DepthOfFieldMode::Bokeh, focal_distance: d, aperture_f_stops: f, max_circle_of_confusion_diameter: 48.0, ..default() } }, DepthOfField);
    toggle!(e.motion_blur > 0.0, MotionBlur { shutter_angle: e.motion_blur, samples: 4 }, MotionBlur);
    toggle!(e.vignette > 0.0, Vignette { intensity: e.vignette, ..default() }, Vignette);
    toggle!(e.chroma > 0.0, ChromaticAberration { intensity: e.chroma * 0.02, ..default() }, ChromaticAberration);
    toggle!(e.distortion != 0.0, LensDistortion { intensity: e.distortion, scale: 1.0 - e.distortion.abs() * 0.35, ..default() }, LensDistortion);
    toggle!(e.sharpen > 0.0, ContrastAdaptiveSharpening { enabled: true, sharpening_strength: e.sharpen, denoise: false }, ContrastAdaptiveSharpening);
    let shafts = e.volumetric > 0.0 || e.shafts;
    toggle!(shafts, VolumetricFog { ambient_intensity: 0.0, step_count: e.volumetric_steps, jitter: 0.5, ..default() }, VolumetricFog);
    let aa = if fast && e.aa == Aa::Taa { Aa::Smaa } else { e.aa };
    toggle!(aa == Aa::Taa, TemporalAntiAliasing::default(), TemporalAntiAliasing);
    toggle!(aa == Aa::Smaa, Smaa::default(), Smaa);
    toggle!(aa == Aa::Fxaa, Fxaa::default(), Fxaa);
    c.insert(if aa == Aa::Msaa { Msaa::Sample4 } else { Msaa::Off });
    if aa == Aa::Taa || e.motion_blur > 0.0 { c.insert(MotionVectorPrepass); } else { c.remove::<MotionVectorPrepass>(); }
    grade(world, &e);
    let mut c = world.entity_mut(cam);
    if e.fog_density > 0.0 {
        let f = e.fog_color.unwrap_or(e.horizon);
        let sun = e.sun_color * e.fog_sun * e.sunlight(255.0);
        c.insert(DistanceFog { color: Color::linear_rgb(f.x, f.y, f.z), directional_light_color: Color::linear_rgb(sun.x, sun.y, sun.z), directional_light_exponent: 18.0, falloff: FogFalloff::ExponentialSquared { density: e.fog_density } });
    } else {
        c.remove::<DistanceFog>();
    }
}

fn grade(world: &mut World, e: &Env) {
    let neutral = e.contrast == 1.0 && e.saturation == 1.0 && e.lift == Vec3::ZERO && e.gain == Vec3::ONE && e.grain == 0.0;
    let u = vec![("gain".into(), e.gain.extend(0.0), 4), ("lift".into(), e.lift.extend(0.0), 4), ("tone".into(), vec4(e.contrast, e.saturation, e.grain, 0.0), 4)];
    let mut fx = world.resource_mut::<crate::post::Effects>();
    if neutral {
        fx.list.retain(|x| x.name != "grade");
    } else if let Some(g) = fx.list.iter_mut().find(|x| x.name == "grade") {
        g.uniforms = u;
    } else if let Err(m) = crate::post::set(world, "grade", false, 1000.0, 1.0, crate::post::GRADE, "", u, vec![]) {
        error!("grade: {m}");
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Keeps an object centred on the camera.
#[derive(Component)]
pub struct FollowCamera;
pub fn follow_camera(cam: Query<&Transform, (With<MainCamera>, Without<FollowCamera>)>, mut q: Query<&mut Transform, With<FollowCamera>>) {
    if let Ok(c) = cam.single() {
        q.iter_mut().for_each(|mut t| t.translation = c.translation);
    }
}
