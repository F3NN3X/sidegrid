//! The colour of a cover: that of the hue there is most of, the stronger the more it counts, as 1.x finds it. Whoever draws with it still
//! has to see that it can be read on what it has there.

/// How many parts the hues are counted in.
const PARTS: usize = 36;
/// Less colour than this in a pixel is grey, and with less of it in all a cover has no colour.
const GREY: f64 = 0.12;
const LEAST: f64 = 0.02;

/// Hue in degrees, saturation and lightness.
fn hsl([r, g, b]: [f64; 3]) -> (f64, f64, f64) {
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (light, delta) = ((high + low) / 2.0, high - low);
    if delta == 0.0 {
        return (0.0, 0.0, light);
    }
    let hue = if high == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if high == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (hue * 60.0, delta / (1.0 - (2.0 * light - 1.0).abs()), light)
}

fn hex(hue: f64, saturation: f64, light: f64) -> String {
    let channel = |n: f64| {
        let k = (n + hue / 30.0) % 12.0;
        let wave = (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        ((light - saturation * light.min(1.0 - light) * wave) * 255.0).round() as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(0.0),
        channel(8.0),
        channel(4.0)
    )
}

/// The colour of these pixels, four bytes each: red, green, blue and how solid it is. None for a picture that is grey.
pub fn of(pixels: &[u8]) -> Option<String> {
    // Of each part of the hues: how much there is, and with that the hue, the saturation and the lightness.
    let mut parts = [[0.0f64; 4]; PARTS];
    let (mut count, mut all) = (0u32, 0.0);
    for pixel in pixels.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128) {
        count += 1;
        let (hue, saturation, light) =
            hsl([pixel[0], pixel[1], pixel[2]].map(|v| f64::from(v) / 255.0));
        if saturation < GREY {
            continue;
        }
        let weight = saturation * saturation * (1.0 - (light - 0.5).abs());
        let part = &mut parts[((hue / 360.0 * PARTS as f64) as usize).min(PARTS - 1)];
        for (sum, value) in part.iter_mut().zip([1.0, hue, saturation, light]) {
            *sum += weight * value;
        }
        all += weight;
    }
    if count == 0 || all < LEAST * f64::from(count) {
        return None;
    }
    let [weight, hue, saturation, light] =
        parts.into_iter().max_by(|a, b| a[0].total_cmp(&b[0]))?;
    // In the middle, so that it is a colour on a dark card and on a light one.
    Some(hex(
        hue / weight,
        (saturation / weight).max(0.45),
        (light / weight).clamp(0.38, 0.62),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        let one = |([r, g, b], count): &([u8; 3], usize)| [*r, *g, *b, 255].repeat(*count);
        parts.iter().flat_map(one).collect()
    }

    #[test]
    fn the_colour_there_is_most_of_counts_and_grey_is_none() {
        let mostly_grey = picture(&[([30, 30, 30], 60), ([200, 40, 40], 30), ([40, 60, 200], 10)]);
        assert_eq!(of(&mostly_grey).as_deref(), Some("#c82828"));
        // Nearly black, and still a colour that is seen.
        assert_eq!(
            of(&picture(&[([0, 20, 0], 10)])).as_deref(),
            Some("#00c200")
        );
        assert_eq!(
            of(&picture(&[([90, 90, 92], 50), ([255, 255, 255], 50)])),
            None
        );
        assert_eq!(of(&[]), None);
    }
}
