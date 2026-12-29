// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A sheet of paper that flies off to the right. assets/lofile.svg is the same
//! picture.

/// What the icon tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Ready,
    /// Files are on their way.
    Moving,
    /// Something is wrong.
    Trouble,
}

const LIGHT: [f32; 3] = [167.0, 139.0, 250.0];
const DEEP: [f32; 3] = [109.0, 40.0, 217.0];
const GREY: [f32; 3] = [140.0, 148.0, 163.0];

/// Whether a point belongs to a line with round ends.
fn line(p: (f32, f32), a: (f32, f32), b: (f32, f32), thick: f32) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = (p.0 - a.0) * dx + (p.1 - a.1) * dy;
    let t = (along / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy) < thick / 2.0
}

/// Whether a point belongs to the picture. The whole icon is 1 wide.
fn inside(x: f32, y: f32) -> bool {
    let p = (x, y);
    // The sheet, with a cut corner.
    let sheet = (0.34..0.94).contains(&x)
        && (0.10..0.90).contains(&y)
        && (x - 0.74).max(0.0) + (0.30 - y).max(0.0) < 0.20;
    // The arrow is cut out of it.
    let arrow = line(p, (0.46, 0.55), (0.80, 0.55), 0.09)
        || line(p, (0.80, 0.55), (0.67, 0.42), 0.09)
        || line(p, (0.80, 0.55), (0.67, 0.68), 0.09);
    let wind = line(p, (0.14, 0.32), (0.25, 0.32), 0.08)
        || line(p, (0.07, 0.55), (0.25, 0.55), 0.08)
        || line(p, (0.14, 0.78), (0.25, 0.78), 0.08);
    sheet && !arrow || wind
}

/// RGBA pixels.
pub fn pixels(size: u32, mood: Mood) -> Vec<u8> {
    // Every pixel is the average of 4 x 4 points, for smooth edges.
    let n = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for i in 0..size * size {
        let (px, py) = (i % size, i / size);
        let (mut sum, mut hits) = ([0.0f32; 3], 0);
        for s in 0..n * n {
            let at = |p: u32, s: u32| {
                (p as f32 + (s as f32 + 0.5) / n as f32) / size as f32
            };
            let Some(c) = colour(at(px, s % n), at(py, s / n), mood) else {
                continue;
            };
            hits += 1;
            for k in 0..3 {
                sum[k] += c[k]
            }
        }
        for v in sum {
            out.push((v / hits.max(1) as f32) as u8)
        }
        out.push((hits * 255 / (n * n)) as u8);
    }
    out
}

fn colour(x: f32, y: f32, mood: Mood) -> Option<[f32; 3]> {
    if mood != Mood::Ready {
        // A dot with a white rim, in the corner.
        let d = (x - 0.79).hypot(y - 0.21);
        if d < 0.17 {
            return Some(match mood {
                Mood::Moving => [251.0, 146.0, 60.0],
                _ => [220.0, 38.0, 38.0],
            });
        }
        if d < 0.22 {
            return Some([255.0; 3]);
        }
    }
    if !inside(x, y) {
        return None;
    }
    if mood == Mood::Trouble {
        return Some(GREY);
    }
    let mut c = LIGHT;
    for k in 0..3 {
        c[k] += (DEEP[k] - c[k]) * (x + y) / 2.0
    }
    Some(c)
}

#[test]
fn the_icon_shows_what_is_going_on() {
    let all = [Mood::Ready, Mood::Moving, Mood::Trouble];
    let [ready, moving, trouble] = all.map(|m| pixels(24, m));
    assert_eq!(ready.len(), 24 * 24 * 4);
    assert!(ready != moving && moving != trouble);
}
