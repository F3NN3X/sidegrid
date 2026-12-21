//! The sound by pitch: the last samples of what is played, as bands from low to high, 0 to 100.
use std::f32::consts::PI;

/// How many samples are looked at: about 40 ms at 48 kHz.
pub const WINDOW: usize = 2048;
/// How many bands there are.
pub const BANDS: usize = 32;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 16_000.0;
/// What a band at this many dB under full shows as 0.
const FLOOR_DB: f32 = 70.0;

/// The bands of `samples` (mono, at most `WINDOW` of the last ones are used), each 0 to 100.
pub fn bands(samples: &[f32], rate: f32) -> Vec<f64> {
    let samples = &samples[samples.len().saturating_sub(WINDOW)..];
    let mut parts: Vec<(f32, f32)> = (0..WINDOW)
        .map(|i| {
            let hann = 0.5 - 0.5 * (2.0 * PI * i as f32 / (WINDOW - 1) as f32).cos();
            (samples.get(i).copied().unwrap_or(0.0) * hann, 0.0)
        })
        .collect();
    fft(&mut parts);
    // A full-scale sine under a Hann window comes to WINDOW / 4 in its bin.
    let scale = 4.0 / WINDOW as f32;
    let per_bin = rate / WINDOW as f32;
    let top = HIGHEST.min(rate / 2.0);
    (0..BANDS)
        .map(|band| {
            let edge = |n: usize| LOWEST * (top / LOWEST).powf(n as f32 / BANDS as f32);
            let first = (edge(band) / per_bin).floor() as usize;
            let last = ((edge(band + 1) / per_bin).ceil() as usize).max(first + 1);
            let loudest = parts[first.max(1)..last.min(WINDOW / 2)]
                .iter()
                .map(|(re, im)| (re * re + im * im).sqrt() * scale)
                .fold(0.0, f32::max);
            let db = 20.0 * loudest.max(1e-9).log10();
            f64::from(((db + FLOOR_DB) / FLOOR_DB * 100.0).clamp(0.0, 100.0)).round()
        })
        .collect()
}

/// In place; the length is a power of two.
fn fft(x: &mut [(f32, f32)]) {
    let n = x.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            x.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let step = -2.0 * PI / size as f32;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (sin, cos) = (step * k as f32).sin_cos();
                let (a, b) = (x[start + k], x[start + k + size / 2]);
                let t = (b.0 * cos - b.1 * sin, b.0 * sin + b.1 * cos);
                x[start + k] = (a.0 + t.0, a.1 + t.1);
                x[start + k + size / 2] = (a.0 - t.0, a.1 - t.1);
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_lights_the_band_it_is_in_and_silence_none() {
        let rate = 48_000.0;
        let tone: Vec<f32> = (0..WINDOW)
            .map(|i| (2.0 * PI * 1000.0 * i as f32 / rate).sin())
            .collect();
        let lit = bands(&tone, rate);
        let loudest = lit
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        // 1 kHz is a little over half way up from 40 Hz to 16 kHz on a pitch scale.
        assert!((16..=20).contains(&loudest), "{loudest}");
        assert!(lit[loudest] > 90.0);
        assert!(lit[2] < 20.0 && lit[BANDS - 2] < 20.0);
        assert!(bands(&[0.0; WINDOW], rate).iter().all(|b| *b == 0.0));
    }
}
