//! Renders Anytux's wallpaper: twisted bands around a warm light. Needs
//! nothing but Rust and ffmpeg:
//!   rustc -O linux/wallpaper.rs -o /tmp/wallpaper && /tmp/wallpaper 3840 2160 3 |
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

/// Radius, half width, half thickness, where its twist begins, tilt.
const BANDS: [(f32, f32, f32, f32, f32); 4] = [
    (2.35, 0.62, 0.085, 0.3, 0.10),
    (1.72, 0.56, 0.080, 1.1, -0.16),
    (1.14, 0.46, 0.070, 1.9, 0.22),
    (0.64, 0.34, 0.055, 2.7, -0.28),
];

/// How far it is to the nearest band.
fn far(p: V) -> f32 {
    let mut least = f32::MAX;
    for (radius, wide, thick, start, tilt) in BANDS {
        let (s, c) = tilt.sin_cos();
        let (x, y, z) = (p.0 * c + p.2 * s, p.1, p.2 * c - p.0 * s);
        let around = y.atan2(x);
        let (out, up) = ((x * x + y * y).sqrt() - radius, z);
        // Half a turn on the way around, so that it has only one side.
        let (s, c) = (around * 0.5 + start).sin_cos();
        let (a, b) = ((out * c + up * s).abs() - wide, (up * c - out * s).abs() - thick);
        let round = 0.05;
        let (a, b) = (a + round, b + round);
        let edge = (a.max(0.0).powi(2) + b.max(0.0).powi(2)).sqrt() + a.max(b).min(0.0) - round;
        least = least.min(edge);
    }
    least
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
    for _ in 0..260 {
        let d = far(from + way * at);
        light = light.min(0.5 + 0.5 * soft * d / at);
        if light <= 0.0 {
            return 0.0;
        }
        at += (d.abs() * (0.25 + 0.2 * odd)).clamp(0.008, 0.16);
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
    let glow = (-((x - 0.15).powi(2) * 0.9 + (y + 0.05).powi(2) * 1.6)).exp();
    let top = (0.5 + 0.5 * y).clamp(0.0, 1.0);
    V(0.006, 0.005, 0.022) + V(0.008, 0.007, 0.034) * top + V(0.030, 0.008, 0.050) * glow
}

fn see(x: f32, y: f32) -> V {
    let eye = V(-1.5, -1.7, 6.3);
    let front = (V(0.12, 0.05, 0.0) - eye).unit();
    let right = V(-front.2, 0.0, front.0).unit();
    let up = V(
        right.1 * front.2 - right.2 * front.1,
        right.2 * front.0 - right.0 * front.2,
        right.0 * front.1 - right.1 * front.0,
    );
    let way = (front * 2.75 + right * (x + 0.10) + up * (y - 0.16)).unit();
    let mut at = 2.5;
    let mut hit = false;
    for _ in 0..220 {
        let d = far(eye + way * at);
        if d < 0.0007 {
            hit = true;
            break;
        }
        at += d * 0.55;
        if at > 12.0 {
            break;
        }
    }
    if !hit {
        return behind(x, y);
    }
    let p = eye + way * at;
    let n = normal(p);
    let skin = V(0.27, 0.235, 0.78);
    let open = open(p, n);
    let start = p + n * 0.012;
    // A large cool lamp at the upper left, and a faint one from the right.
    let lamp = V(-4.5, 5.5, 5.0);
    let to = (lamp - p).unit();
    let key = (0.35 + 0.65 * n.dot(to)).max(0.0) * lit(start, lamp, 5.0);
    let mut light = V(1.05, 1.02, 1.25) * (key * 0.50);
    let side = V(6.0, -1.5, 2.5);
    light = light + V(0.24, 0.10, 0.55) * ((0.3 + 0.7 * n.dot((side - p).unit())).max(0.0) * 0.55);
    light = light + V(0.10, 0.08, 0.28) * (0.55 + 0.45 * n.1) * open;
    // The warm one in the middle.
    let mut warm = V(0.0, 0.0, 0.0);
    for (place, power, tone) in [
        (V(0.05, -0.10, -0.05), 2.1, V(1.0, 0.25, 0.13)),
        (V(0.55, -0.95, -0.55), 2.2, V(1.0, 0.13, 0.32)),
    ] {
        let way = place - p;
        let far2 = way.dot(way);
        let facing = (0.28 + 0.72 * n.dot(way.unit())).max(0.0);
        warm = warm + tone * (power * facing * lit(start, place, 4.0) / (0.24 + far2 * 0.75));
    }
    let mut color = skin.tint(light) * (0.35 + 0.65 * open) + V(1.0, 0.62, 0.62).tint(warm) * (0.45 + 0.55 * open);
    // A soft shine, and light along the edges.
    let half = (to - way).unit();
    color = color + V(0.9, 0.88, 1.0) * (n.dot(half).max(0.0).powi(28) * 0.16 * key);
    let rim = (1.0 + n.dot(way)).clamp(0.0, 1.0).powi(4);
    color + V(0.42, 0.36, 0.95) * (rim * 0.32 * open)
}

fn curve(v: f32) -> f32 {
    let v = v.max(0.0) * 1.12;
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
