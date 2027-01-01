//! Renders Anytux's wallpaper: a fan of thin ribbons around a warm light. Needs
//! nothing but Rust and ffmpeg:
//!   rustc --edition 2024 -O linux/wallpaper.rs -o /tmp/wallpaper && /tmp/wallpaper 3840 2160 3 |
//!     ffmpeg -f image2pipe -c:v ppm -i - -q:v 2 -y linux/wallpaper.jpg
use std::io::Write;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
struct V(f32, f32, f32);
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> V {
        self * (1.0 / self.len())
    }
    fn tint(self, o: V) -> V {
        V(self.0 * o.0, self.1 * o.1, self.2 * o.2)
    }
}

/// The sheets lie in a ring of this radius and open like a fan, which turns
/// once on its way around.
const SHEETS: usize = 14;
const RING: f32 = 1.5;
const LONG: f32 = 1.45;
const THICK: f32 = 0.022;
const OPEN: f32 = 2.8;
const CURL: f32 = 0.2;
/// How much longer and shorter the sheets get, twice on the way around.
const WAVE: f32 = 0.08;

/// How far it is to the nearest sheet, which one that is, and how far out on it.
fn sheet(p: V) -> (f32, f32, f32) {
    let around = p.1.atan2(p.0);
    let middle = (p.0 * p.0 + p.1 * p.1).sqrt();
    let (out, up) = (middle - RING, p.2);
    let middle = middle.max(0.05);
    let mut least = (f32::MAX, 0.0, 0.0);
    for k in 0..SHEETS {
        let which = k as f32 / (SHEETS - 1) as f32;
        let (s, c) = (around + 1.4 + (which - 0.5) * OPEN).sin_cos();
        let (u, v) = (out * c + up * s + 0.2, up * c - out * s);
        let long = LONG * (1.0 + WAVE * (around * 2.0 + which * 3.0).sin());
        let v = v - CURL * u * u.abs();
        let round = THICK * 0.95;
        let (a, b) = ((u - long * 0.5).abs() - long * 0.5 + round, v.abs() - THICK + round);
        let d = (a.max(0.0).powi(2) + b.max(0.0).powi(2)).sqrt() + a.max(b).min(0.0) - round;
        // Turning stretches space, the more the nearer the middle.
        let reach = (out * out + up * up).sqrt().min(LONG * 1.1);
        let turn = u.abs().min(long + 0.1).max(reach) / middle;
        let bend = 2.0 * CURL * u.clamp(-long, long);
        let swell = LONG * WAVE * 2.0 / middle;
        let d = d / (1.0 + turn * turn + bend * bend + swell * swell).sqrt();
        if d < least.0 {
            least = (d, which, (u / long).clamp(0.0, 1.0));
        }
    }
    least
}

fn far(p: V) -> f32 {
    sheet(p).0 * 0.8
}

fn mix(a: V, b: V, t: f32) -> V {
    let t = t.clamp(0.0, 1.0);
    a * (1.0 - t) + b * t
}

fn normal(p: V) -> V {
    let e = 0.0015;
    let (a, b, c, d) = (V(e, -e, -e), V(-e, -e, e), V(-e, e, -e), V(e, e, e));
    (a * far(p + a) + b * far(p + b) + c * far(p + c) + d * far(p + d)).unit()
}

/// How much of a light of some size gets here.
fn lit(from: V, to: V, soft: f32) -> f32 {
    let way = to - from;
    let (end, way) = (way.len(), way.unit());
    // Steps of a slightly different length for each ray, or they show as ripples.
    let mut odd = from.0.to_bits() ^ from.1.to_bits().rotate_left(11) ^ from.2.to_bits().rotate_left(21);
    odd = (odd ^ odd >> 15).wrapping_mul(0x85eb_ca6b);
    odd = (odd ^ odd >> 13).wrapping_mul(0xc2b2_ae35);
    let odd = (odd >> 16) as f32 / 65536.0;
    let (mut at, mut light) = (0.02 + 0.03 * odd, 1.0f32);
    for _ in 0..240 {
        let d = far(from + way * at);
        light = light.min(0.5 + 0.5 * soft * d / at);
        if light <= 0.0 {
            return 0.0;
        }
        at += (d.abs() * (0.25 + 0.2 * odd)).clamp(0.007, 0.25);
        if at >= end {
            break;
        }
    }
    let l = light.clamp(0.0, 1.0);
    l * l * (3.0 - 2.0 * l)
}

/// How open it is around a point.
fn open(p: V, n: V) -> f32 {
    let (mut shut, mut weight) = (0.0, 1.0);
    for i in 1..=6 {
        let h = 0.07 * i as f32;
        shut += (h - far(p + n * h)).max(0.0) * weight;
        weight *= 0.72;
    }
    (1.0 - 1.1 * shut).clamp(0.0, 1.0)
}

fn behind(x: f32, y: f32) -> V {
    let glow = (-((x - 0.1).powi(2) * 0.55 + (y + 0.25).powi(2) * 0.9)).exp();
    mix(V(0.005, 0.004, 0.018), V(0.010, 0.009, 0.045), 0.5 + 0.5 * y) + V(0.03, 0.01, 0.06) * glow
}

fn see(x: f32, y: f32) -> V {
    let (bx, by) = (x, y);
    // Only the bottom is cut off.
    let (x, y) = (x + 0.1, y + 0.45);
    let (rs, rc) = (-0.5f32).sin_cos();
    let (x, y) = (x * rc - y * rs, x * rs + y * rc);
    let eye = V(0.8, -2.6, 5.9);
    let front = (eye * -1.0).unit();
    let right = V(-front.2, 0.0, front.0).unit();
    let up = V(
        right.1 * front.2 - right.2 * front.1,
        right.2 * front.0 - right.0 * front.2,
        right.0 * front.1 - right.1 * front.0,
    );
    let way = (front * 3.2 + right * x + up * y).unit();
    let mut at = eye.len() - 4.2;
    // Rays along an edge need many steps.
    for _ in 0..3000 {
        let d = far(eye + way * at);
        if d < 0.0004 {
            break;
        }
        at += d * 0.8;
        if at > eye.len() + 4.5 {
            return behind(bx, by);
        }
    }
    let p = eye + way * at;
    let n = normal(p);
    let (_, which, outer) = sheet(p);
    let along = 0.5 + 0.5 * (p.1.atan2(p.0) + which * 2.0).sin();
    let skin = mix(
        mix(V(0.16, 0.14, 0.80), V(0.40, 0.17, 0.85), along),
        V(0.90, 0.20, 0.50),
        (1.0 - outer) * 0.55 + which * 0.25,
    );
    let open = open(p, n);
    let start = p + n * 0.012;
    // A large cool lamp at the upper left, and a faint one from the right.
    let lamp = V(-4.5, 5.5, 5.0);
    let to = (lamp - p).unit();
    let key = (0.35 + 0.65 * n.dot(to)).max(0.0) * lit(start, lamp, 5.0);
    let mut light = V(1.05, 1.02, 1.25) * key;
    let side = V(6.0, -1.5, 2.5);
    light = light + V(0.13, 0.06, 0.34) * ((0.3 + 0.7 * n.dot((side - p).unit())).max(0.0) * 0.55);
    light = light + V(0.13, 0.11, 0.32) * (0.55 + 0.45 * n.1) * open;
    // The warm one in the middle.
    let place = V(0.1, -0.1, 0.0);
    let way_in = place - p;
    let facing = (0.28 + 0.72 * n.dot(way_in.unit())).max(0.0);
    let warm = facing * lit(start, place, 4.0) / (0.12 + way_in.dot(way_in) * 1.5);
    let mut color = skin.tint(light) * (0.35 + 0.65 * open) + V(1.0, 0.125, 0.075) * (warm * (0.45 + 0.55 * open));
    // Some of the light comes through.
    let through = (-n.dot(to)).max(0.0).powi(2) * open;
    color = color + skin.tint(V(0.9, 0.8, 1.1)) * (through * 0.5);
    // A soft shine, and light along the edges.
    let half = (to - way).unit();
    color = color + V(0.9, 0.88, 1.0) * (n.dot(half).max(0.0).powi(28) * 0.16 * key);
    let rim = (1.0 + n.dot(way)).clamp(0.0, 1.0).powi(4);
    color + V(0.42, 0.36, 0.95) * (rim * 0.32 * open)
}

fn curve(v: f32) -> f32 {
    let v = v.max(0.0) * 0.92;
    let v = (v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14);
    v.clamp(0.0, 1.0).powf(1.0 / 2.2)
}

fn main() {
    let args: Vec<usize> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (width, height, fine) = (args[0], args[1], args[2]);
    let mut picture = vec![0u8; width * height * 3];
    let next = std::sync::Mutex::new(picture.chunks_mut(width * 3).enumerate());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)) {
            s.spawn(|| {
                loop {
                    let Some((row, line)) = next.lock().unwrap().next() else {
                        return;
                    };
                    for col in 0..width {
                        let mut sum = V(0.0, 0.0, 0.0);
                        for i in 0..fine * fine {
                            let (i, j) = ((i % fine) as f32 + 0.5, (i / fine) as f32 + 0.5);
                            let x = (col as f32 + i / fine as f32) * 2.0 / height as f32 - width as f32 / height as f32;
                            let y = 1.0 - (row as f32 + j / fine as f32) * 2.0 / height as f32;
                            let c = see(x, y);
                            sum = sum + V(curve(c.0), curve(c.1), curve(c.2));
                        }
                        let c = sum * (255.0 / (fine * fine) as f32);
                        // A little noise, or dark gradients show steps.
                        let mut seed = (row * width + col) as u32;
                        for (i, v) in [c.0, c.1, c.2].into_iter().enumerate() {
                            seed = (seed ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
                            seed ^= seed >> 13;
                            line[col * 3 + i] = (v + (seed & 0xffff) as f32 / 65536.0) as u8;
                        }
                    }
                }
            });
        }
    });
    let mut out = std::io::stdout().lock();
    write!(out, "P6\n{width} {height}\n255\n").unwrap();
    out.write_all(&picture).unwrap();
}
