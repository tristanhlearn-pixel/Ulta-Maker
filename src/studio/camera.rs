//! The editing camera. Right mouse looks around and WASD flies, middle mouse slides, Alt with the left
//! button orbits, the wheel moves closer, F frames the selection. In the modelling view, where all is
//! about one object, the right button orbits too.
use super::{Page, Studio};
use crate::env::MainCamera;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy_egui::EguiContexts;

pub fn fly(mut ctx: EguiContexts, mut s: ResMut<Studio>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mv: Res<AccumulatedMouseMotion>, wheel: Res<AccumulatedMouseScroll>, time: Res<Time<Real>>, real: Res<super::RealInput>, mut last: Local<Option<Vec2>>, mut cam: Query<(&mut Transform, &Projection), With<MainCamera>>) {
    if s.page != Page::Edit || !s.fly || s.tab != 0 { return; }
    let Ok((mut t, proj)) = cam.single_mut() else { return };
    let over = s.over_view;
    let typing = ctx.ctx_mut().is_ok_and(|c| c.egui_wants_keyboard_input());
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if [MouseButton::Right, MouseButton::Middle].iter().any(|b| mouse.just_pressed(*b)) || (alt && mouse.just_pressed(MouseButton::Left)) { s.dragging = over; }
    if !mouse.any_pressed([MouseButton::Right, MouseButton::Middle, MouseButton::Left]) { s.dragging = false; }
    let shaping = s.modeler.is_some();
    let orbit = alt && mouse.pressed(MouseButton::Left) || shaping && mouse.pressed(MouseButton::Right);
    // Remote desktops and virtual machines may report where the pointer is, but not how it moves.
    let moved = real.cursor.zip(*last).map_or(Vec2::ZERO, |(a, b)| a - b);
    *last = real.cursor;
    let fresh = mouse.get_just_pressed().next().is_some();
    let d = if fresh { Vec2::ZERO } else if mv.delta == Vec2::ZERO { moved } else { mv.delta };
    let (mut yaw, mut pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
    if s.dragging {
        let turn = |yaw: &mut f32, pitch: &mut f32| { *yaw -= d.x * 0.0032; *pitch = (*pitch - d.y * 0.0032).clamp(-1.55, 1.55); };
        if mouse.pressed(MouseButton::Right) && !shaping {
            turn(&mut yaw, &mut pitch);
            t.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
        } else if mouse.pressed(MouseButton::Middle) {
            let k = s.pivot_dist * 0.0016;
            let m = t.rotation * vec3(-d.x * k, d.y * k, 0.0);
            t.translation += m;
        } else if orbit {
            let pivot = t.translation + t.rotation * Vec3::NEG_Z * s.pivot_dist;
            turn(&mut yaw, &mut pitch);
            t.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
            t.translation = pivot - t.rotation * Vec3::NEG_Z * s.pivot_dist;
        }
    }
    let notches = match wheel.unit { MouseScrollUnit::Line => wheel.delta.y, MouseScrollUnit::Pixel => wheel.delta.y / 50.0 };
    if s.dragging && mouse.pressed(MouseButton::Right) && !typing && !shaping {
        // The wheel sets flying speed while looking around.
        s.fly_speed = (s.fly_speed * 1.18f32.powf(notches)).clamp(0.2, 400.0);
        let axis = |a: KeyCode, b: KeyCode| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
        let m = vec3(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyE, KeyCode::KeyQ), axis(KeyCode::KeyS, KeyCode::KeyW));
        let fast = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 4.0 } else { 1.0 };
        let step = t.rotation * m.normalize_or_zero() * s.fly_speed * fast * time.delta_secs().min(0.1);
        t.translation += step;
    } else if over && notches != 0.0 {
        let k = s.pivot_dist * (1.0 - 0.86f32.powf(notches));
        let f = t.rotation * Vec3::NEG_Z;
        t.translation += f * k;
        s.pivot_dist = (s.pivot_dist - k).max(0.3);
    }
    if let Some((c, r)) = s.frame.take() {
        let fov = if let Projection::Perspective(p) = proj { p.fov } else { 1.0 };
        s.pivot_dist = (r / (fov * 0.5).sin()).max(0.4) * 1.15;
        t.translation = c - t.rotation * Vec3::NEG_Z * s.pivot_dist;
    }
}
