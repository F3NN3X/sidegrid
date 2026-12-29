//! How loud is told as a number. Wave Link's fits are from measurements with test tones, within 0.2 dB on a level of 0.1 to 1 and
//! carried below that. A level of 0 or less is silence, which has no dB, so every fit answers None there.

/// Two decimals, and never -0.
pub fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0 + 0.0
}

/// A meter's 0 to 1 as dBFS: `60 p - 60`, the same for a channel, an output, a mix and an input.
pub fn meter_db(fraction: f64) -> Option<f64> {
    (fraction > 0.0).then(|| round2(60.0 * fraction - 60.0))
}

/// What a meter shows for a peak of sound as Windows gives it (an amplitude, 1 is full): on the same scale as `meter_db`.
pub fn meter_of_amplitude(amplitude: f64) -> f64 {
    if amplitude <= 0.0 {
        return 0.0;
    }
    ((20.0 * amplitude.log10() + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// The same peak in dB, also far below where a meter ends. None for silence, and for what is less than anybody could hear.
pub fn amplitude_db(amplitude: f64) -> Option<f64> {
    let db = round2(20.0 * amplitude.max(0.0).log10());
    (db > -120.0).then_some(db)
}

/// A channel's fader as gain: `-84 (1 - l^0.245)`.
pub fn channel_fader_db(level: f64) -> Option<f64> {
    (level > 0.0).then(|| round2(-84.0 * (1.0 - level.powf(0.245))))
}

/// How much of a channel goes to one mix, as gain: `-171 (1 - l^0.22)`.
pub fn mix_send_db(level: f64) -> Option<f64> {
    (level > 0.0).then(|| round2(-171.0 * (1.0 - level.powf(0.22))))
}

/// A mix's master, the real change of the signal, as gain: `34.8 log10 l`.
pub fn mix_master_db(level: f64) -> Option<f64> {
    (level > 0.0).then(|| round2(34.8 * level.log10()))
}

/// An input's gain in dB, from Wave Link's own table of `[value, dB]` pairs that go up. None for an empty or a broken one: such a gain
/// has no dB.
pub fn gain_db(value: f64, table: &[(f64, f64)]) -> Option<f64> {
    let (first, last) = (table.first()?, table.last()?);
    let pair = table
        .windows(2)
        .find(|pair| value > pair[0].0 && value <= pair[1].0);
    let db = match pair {
        Some([(x0, y0), (x1, y1)]) => y0 + (value - x0) / (x1 - x0) * (y1 - y0),
        _ if value <= first.0 => first.1,
        _ => last.1,
    };
    Some(round2(db))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scales_are_full_at_one_and_silent_at_zero() {
        assert_eq!(meter_db(1.0), Some(0.0));
        assert_eq!(meter_db(0.5), Some(-30.0));
        assert_eq!(meter_db(0.0), None);
        assert_eq!(meter_of_amplitude(1.0), 1.0);
        assert_eq!(meter_of_amplitude(0.0), 0.0);
        // Half the amplitude is -6 dB, and a meter at -60 dB or under shows nothing.
        assert_eq!(meter_db(meter_of_amplitude(0.5)), Some(-6.02));
        assert_eq!(meter_of_amplitude(0.0001), 0.0);
        assert_eq!([0.0001, 0.0].map(amplitude_db), [Some(-80.0), None]);
        for fit in [channel_fader_db, mix_send_db, mix_master_db] {
            assert_eq!(fit(1.0), Some(0.0));
            assert_eq!(fit(0.0), None);
        }
        assert_eq!(mix_master_db(0.1), Some(-34.8));
        let table = [(0.0, 0.0), (0.5, 20.0), (1.0, 40.0)];
        let gains = [-1.0, 0.25, 0.75, 2.0].map(|value| gain_db(value, &table));
        assert_eq!(gains, [0.0, 10.0, 30.0, 40.0].map(Some));
        assert_eq!(gain_db(0.5, &[]), None);
    }
}
