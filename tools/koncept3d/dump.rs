//! Writes the first course of Hopp, as the page sees it in one frame, as JSON.
use hopp::course::{Course, Kind};
use hopp::scene::{grid, part, slab_box, CLOUD_Y};
use hopp::view::{TILT_COS, TILT_SIN};
use hopp::world::{Input, World, HALF, TALL};
use std::fmt::Write;
use std::rc::Rc;

fn v(p: [f32; 3]) -> String {
    format!("[{},{},{}]", p[0], p[1], p[2])
}

fn main() {
    let (w, h) = (1280.0f32, 800.0f32);
    let mut world = World::new(Rc::new(Course::first()));
    for _ in 0..37 {
        world.advance(16, Input { x: 0.0, z: 0.0, hold: false });
    }
    let c = world.cam;
    let eye = [
        c[0],
        c[1] + hopp::LOOK_UP + hopp::EYE_UP,
        c[2] + hopp::LOOK_AHEAD - hopp::EYE_BACK,
    ];
    let focal = 1.07 * h.min(w * 0.85);
    let centre = (w / 2.0, h * 0.52);
    let course = &world.course;
    let clock = world.clock_ms;
    let mut o = String::new();
    write!(o, "{{\"size\":[{w},{h}],\"eye\":{},\"focal\":{focal},\"centre\":[{},{}],", v(eye), centre.0, centre.1).unwrap();
    write!(o, "\"tilt\":[{},{}],\"clock\":{clock},", TILT_SIN, TILT_COS).unwrap();
    write!(o, "\"figure\":{{\"pos\":{},\"face\":[{},{}],\"half\":{HALF},\"tall\":{TALL}}},", v(world.pos), world.face.0, world.face.1).unwrap();
    o.push_str("\"slabs\":[");
    for (i, s) in course.slabs.iter().enumerate() {
        let b = course.box_of(i, clock);
        let full = slab_box(s, &b);
        let kind = match s.kind { Kind::Ground => "ground", Kind::Goal => "goal", Kind::Mover => "mover", Kind::Spring => "spring" };
        if i > 0 { o.push(','); }
        write!(o, "{{\"kind\":\"{kind}\",\"check\":{},\"min\":{},\"max\":{},\"keel\":{}}}", s.check, v(b.min), v(b.max), b.min[1] - full.min[1]).unwrap();
    }
    o.push_str("],\"coins\":[");
    o.push_str(&course.coins.iter().map(|p| v(*p)).collect::<Vec<_>>().join(","));
    o.push_str("],\"isles\":[");
    for (n, i) in course.isles.iter().enumerate() {
        if n > 0 { o.push(','); }
        write!(o, "{{\"x\":{},\"top\":{},\"z\":{},\"w\":{},\"d\":{},\"near\":{}}}", i.x, i.top, i.z, i.w, i.d, n < course.near_isles).unwrap();
    }
    o.push_str("],\"trees\":[");
    for (n, t) in course.trees.iter().enumerate() {
        if n > 0 { o.push(','); }
        write!(o, "{{\"at\":{},\"size\":{},\"bloom\":{},\"from\":{},\"isle\":{}}}", v(t.at), t.size, t.bloom, t.from, t.isle).unwrap();
    }
    // The clouds as `scene::clouds` places them at level 5.
    o.push_str("],\"clouds\":[");
    const CELL: f32 = 15.0;
    let share = 0.55;
    let wind = clock as f32 * 0.0007;
    let high = eye[1] - CLOUD_Y;
    let s = (centre.1 - h) / focal;
    let near = high * (TILT_COS + s * TILT_SIN) / (TILT_SIN - s * TILT_COS);
    let first = ((eye[2] + near - CELL) / CELL).floor() as i32;
    let last = ((eye[2] + 170.0) / CELL).floor() as i32;
    let mut firstc = true;
    for j in (first..=last).rev() {
        let dz = (j as f32 + 0.5) * CELL - eye[2];
        let ez = (dz * TILT_COS + high * TILT_SIN).max(1.0);
        let halfw = w * 0.5 * ez / focal + 12.0;
        let mid = eye[0] - wind;
        let from = ((mid - halfw) / CELL).floor() as i32;
        let to = ((mid + halfw) / CELL).floor() as i32;
        for i in from..=to {
            let n = grid(i, j, 0xC1);
            if part(n, 0) >= share { continue; }
            let p = [
                (i as f32 + 0.2 + 0.6 * part(n, 8)) * CELL + wind,
                CLOUD_Y + (part(n, 16) - 0.5) * 4.0,
                (j as f32 + 0.2 + 0.6 * part(n, 24)) * CELL,
            ];
            let size = 5.0 + 5.0 * part(n, 12);
            if !firstc { o.push(','); }
            firstc = false;
            write!(o, "{{\"at\":{},\"size\":{size},\"seed\":{n}}}", v(p)).unwrap();
        }
    }
    write!(o, "],\"goal\":{}}}", course.goal).unwrap();
    println!("{o}");
}
