// A picture of everything around: left to right all the way round, its middle at -Z.
fn photo_px(p: vec2<i32>) -> vec3<f32> {
    let s = vec2<i32>(K.clouds.xy);
    let q = vec2<i32>(((p.x % s.x) + s.x) % s.x, clamp(p.y, 0, s.y - 1));
    return photo[q.x + q.y * s.x].rgb;
}
fn photo_sky(dir: vec3<f32>) -> vec3<f32> {
    let u = fract((atan2(dir.x, -dir.z) - K.clouds.z) / TAU + 0.5);
    let v = acos(clamp(dir.y, -1.0, 1.0)) / (TAU * 0.5);
    let p = vec2<f32>(u, v) * K.clouds.xy - 0.5;
    let i = vec2<i32>(floor(p)); let f = fract(p);
    let c = mix(mix(photo_px(i), photo_px(i + vec2<i32>(1, 0)), f.x), mix(photo_px(i + vec2<i32>(0, 1)), photo_px(i + vec2<i32>(1, 1)), f.x), f.y);
    return min(c, vec3<f32>(K.cloudcol.x)) * K.clouds.w;
}
