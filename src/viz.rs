use ratatui::style::Color;

pub const MODES: &[&str] = &["Off", "Bars", "Flame", "Rain", "Dream"];
pub const BANDS: usize = 8;
/// Frequency bands (Hz) analysed inside mpv; level data arrives via `player::Ev::Band`.
pub const EDGES: [(u32, u32); BANDS] = [
    (40, 100),
    (100, 200),
    (200, 400),
    (400, 800),
    (800, 1600),
    (1600, 3200),
    (3200, 6400),
    (6400, 14000),
];

const FLAME: &[u8] = b" .:^*sx#S@";
const DREAM: [char; 7] = [' ', '·', '+', '▴', '▲', '○', '●'];
const EIGHTHS: [char; 8] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇'];

/// Maps intensity 0..1 onto the theme accent: dark shade -> accent -> pale highlight.
/// ANSI accents (the System theme) can't be shaded, so they use the terminal's own colours.
fn ramp(accent: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    match accent {
        Color::Rgb(r, g, b) => {
            let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
            let ch = |c: u8| {
                let c = c as f32;
                if t > 0.97 {
                    lerp(c, 255.0, 0.5)
                } else {
                    lerp(c * 0.12, c * 0.85, t)
                }
            };
            Color::Rgb(ch(r) as u8, ch(g) as u8, ch(b) as u8)
        }
        _ if t > 0.97 => Color::White,
        c if t > 0.35 => c,
        _ => Color::DarkGray,
    }
}

pub struct Viz {
    acc: [f32; BANDS],   // loudest dB seen per band since the last step
    refdb: [f32; BANDS], // slowly falling per-band reference, so quiet music still moves
    pub lv: [f32; BANDS],
    t: f32,
    seed: u64,
    pub w: usize,
    pub h: usize,
    pub cells: Vec<(char, Color)>,
    heat: Vec<f32>,
    rain: Vec<f32>,
    rain_ch: Vec<char>,
    head: Vec<f32>,
    speed: Vec<f32>,
    pub accent: Color,
}

impl Viz {
    pub fn new() -> Viz {
        Viz {
            acc: [-90.0; BANDS],
            refdb: [-50.0; BANDS],
            lv: [0.0; BANDS],
            t: 0.0,
            seed: 0x2545F4914F6CDD1D,
            w: 0,
            h: 0,
            cells: vec![],
            heat: vec![],
            rain: vec![],
            rain_ch: vec![],
            head: vec![],
            speed: vec![],
            accent: Color::Reset,
        }
    }

    pub fn feed(&mut self, band: usize, db: f32) {
        if let Some(a) = self.acc.get_mut(band) {
            *a = a.max(db);
        }
    }

    fn rnd(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    fn level_at(&self, p: f32) -> f32 {
        let p = p.clamp(0.0, (BANDS - 1) as f32);
        let (i, f) = (p.floor() as usize, p - p.floor());
        self.lv[i] * (1.0 - f) + self.lv[(i + 1).min(BANDS - 1)] * f
    }

    pub fn step(&mut self, dt: f32, w: usize, h: usize, mode: usize, accent: Color) {
        self.accent = accent;
        let dt = dt.clamp(0.001, 0.25);
        let k = dt / 0.05;
        for b in 0..BANDS {
            let db = self.acc[b];
            self.refdb[b] = db.max(self.refdb[b] - dt).max(-50.0);
            // 36 dB window under the band's own recent peak, squared so only real peaks reach the top
            let target = ((db - (self.refdb[b] - 36.0)) / 36.0)
                .clamp(0.0, 1.0)
                .powi(2);
            self.lv[b] = target.max(self.lv[b] * 0.85f32.powf(k));
            self.acc[b] = -90.0;
        }
        if (w, h) != (self.w, self.h) {
            (self.w, self.h) = (w, h);
            self.heat = vec![0.0; w * h];
            self.rain = vec![0.0; w * h];
            self.rain_ch = vec![' '; w * h];
            self.head = vec![-1.0; w];
            self.speed = vec![0.0; w];
        }
        self.cells.clear();
        self.cells.resize(w * h, (' ', Color::Reset));
        if w == 0 || h == 0 {
            return;
        }
        let energy = self.lv.iter().sum::<f32>() / BANDS as f32;
        let bass = (self.lv[0] + self.lv[1]) / 2.0;
        self.t += dt * (0.6 + bass * 3.0);
        match mode {
            1 => self.bars(),
            2 => self.flame(),
            3 => self.rain(k, energy, bass),
            4 => self.dream(energy, bass),
            _ => {}
        }
    }

    fn bars(&mut self) {
        let (w, h) = (self.w, self.h);
        let nb = (w / 3).max(1);
        let x0 = (w - (nb * 3).min(w)) / 2;
        for i in 0..nb {
            let p = i as f32 / (nb - 1).max(1) as f32 * (BANDS - 1) as f32;
            let jitter = 0.9 + 0.1 * (self.t * 7.0 + i as f32 * 1.7).sin();
            let v = (self.level_at(p) * jitter * h as f32 * 0.95).min(h as f32);
            for y in 0..h {
                let from_bottom = (h - 1 - y) as f32;
                let fill = (v - from_bottom).clamp(0.0, 1.0);
                let ch = if fill >= 1.0 {
                    '█'
                } else {
                    EIGHTHS[(fill * 8.0) as usize]
                };
                if ch != ' ' {
                    let color = ramp(self.accent, 0.3 + 0.7 * from_bottom / h as f32);
                    for dx in 0..2 {
                        if x0 + i * 3 + dx < w {
                            self.cells[y * w + x0 + i * 3 + dx] = (ch, color);
                        }
                    }
                }
            }
        }
    }

    fn flame(&mut self) {
        let (w, h) = (self.w, self.h);
        for x in 0..w {
            let src = self.level_at(x as f32 / w as f32 * (BANDS - 1) as f32);
            let r = self.rnd();
            self.heat[(h - 1) * w + x] = (0.12 + src * 1.1 + r * 0.25).min(1.2);
        }
        let cool = 2.6 / h as f32; // flames reach roughly half the screen at full level
        for y in 0..h - 1 {
            for x in 0..w {
                let at = |yy: usize, xx: isize| {
                    self.heat[yy.min(h - 1) * w + xx.clamp(0, w as isize - 1) as usize]
                };
                let xi = x as isize;
                let avg =
                    (at(y + 1, xi - 1) + at(y + 1, xi) + at(y + 1, xi + 1) + at(y + 2, xi)) / 4.0;
                let r = self.rnd();
                self.heat[y * w + x] = (avg - cool * (0.6 + r * 0.8)).max(0.0);
            }
        }
        let accent = self.accent;
        for (c, &v) in self.cells.iter_mut().zip(&self.heat) {
            let v = v.clamp(0.0, 1.0);
            if v > 0.04 {
                let ch = FLAME[(v * (FLAME.len() - 1) as f32) as usize] as char;
                *c = (ch, ramp(accent, v));
            }
        }
    }

    fn rain(&mut self, k: f32, energy: f32, bass: f32) {
        let (w, h) = (self.w, self.h);
        for v in self.rain.iter_mut() {
            *v *= 0.9f32.powf(k);
        }
        for x in 0..w {
            if self.head[x] < 0.0 {
                let (a, b) = (self.rnd(), self.rnd());
                if a < (0.01 + energy * 0.12 + bass * 0.1) * k {
                    (self.head[x], self.speed[x]) = (0.0, 0.4 + b * 0.8 + bass);
                }
            } else {
                self.head[x] += self.speed[x] * k;
                let y = self.head[x] as usize;
                if y >= h {
                    self.head[x] = -1.0;
                } else {
                    let n = self.rnd();
                    let code = if n < 0.7 {
                        0xFF66 + (n / 0.7 * 55.0) as u32
                    } else {
                        0x30 + ((n - 0.7) / 0.3 * 42.0) as u32
                    };
                    self.rain[y * w + x] = 1.0;
                    self.rain_ch[y * w + x] = char::from_u32(code).unwrap_or('0');
                }
            }
        }
        for i in 0..w * h {
            let v = self.rain[i];
            if v > 0.08 {
                self.cells[i] = (
                    self.rain_ch[i],
                    ramp(self.accent, if v > 0.97 { 1.0 } else { v * 0.9 }),
                );
            }
        }
    }

    fn dream(&mut self, energy: f32, bass: f32) {
        let (w, h, t) = (self.w, self.h, self.t);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        for y in 0..h {
            for x in 0..w {
                let (xf, yf) = (x as f32, y as f32);
                let d = (((xf - cx) / 2.0).powi(2) + (yf - cy).powi(2)).sqrt();
                let s = (xf * 0.13 + t * 0.7).sin()
                    + (yf * 0.35 - t * 0.5 + bass * 3.0).sin()
                    + ((xf + yf * 2.0) * 0.09 + t * 0.3).sin()
                    + (d * 0.4 - t * 1.2).sin();
                let v = (s / 4.0 + 1.0) / 2.0;
                let val = (v.powf(1.5) * (0.35 + 1.4 * energy)).clamp(0.0, 1.0);
                let idx = (val * (DREAM.len() - 1) as f32).round() as usize;
                if idx > 0 {
                    self.cells[y * w + x] = (DREAM[idx], ramp(self.accent, 0.25 + val * 0.75));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_runs_at_any_size() {
        let mut v = Viz::new();
        for mode in 0..MODES.len() {
            for (w, h) in [(0, 0), (1, 1), (80, 24), (200, 60)] {
                v.feed(0, -10.0);
                v.step(
                    0.05,
                    w,
                    h,
                    mode,
                    if mode % 2 == 0 {
                        Color::Cyan
                    } else {
                        Color::Rgb(203, 166, 247)
                    },
                );
                assert_eq!(v.cells.len(), w * h);
            }
        }
    }

    #[test]
    fn loud_band_raises_level_and_silence_decays_it() {
        let mut v = Viz::new();
        v.feed(2, -12.0);
        v.step(0.05, 40, 10, 1, Color::Cyan);
        assert!(v.lv[2] > 0.9);
        for _ in 0..40 {
            v.step(0.05, 40, 10, 1, Color::Cyan);
        }
        assert!(v.lv[2] < 0.05);
    }
}
