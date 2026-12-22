//! Smaller copies of a model's texture, for drawing it far away.
//!
//! Without them a distant surface reads one texel in every several, a different
//! one each frame, and shimmers as the camera moves.

/// What a texture's numbers mean, which decides how they may be averaged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MipContent {
    /// sRGB color, averaged as light. `cutoff` is the texture alpha below which
    /// the material cuts a hole, for a material that does.
    Color { cutoff: Option<f32> },
    /// Normals, roughness and metalness, averaged as they are.
    Data,
}

/// How many levels a full chain has, down to a single texel.
pub(super) const fn level_count(width: u32, height: u32) -> u32 {
    let longest = if width > height { width } else { height };
    u32::BITS - longest.leading_zeros()
}

/// Every level, largest first and end to end, as `create_texture_with_data`
/// reads them.
pub(super) fn chain(width: u32, height: u32, rgba: &[u8], content: MipContent) -> Vec<u8> {
    let decode = decoder(content);
    let cutoff = match content {
        MipContent::Color { cutoff } => cutoff,
        MipContent::Data => None,
    };
    let wanted = cutoff.map(|cutoff| coverage(rgba, cutoff, 1.0));

    let mut levels = rgba.to_vec();
    let mut size = [width as usize, height as usize];
    let mut previous = rgba.to_vec();
    while size != [1, 1] {
        let next = size.map(|side| (side / 2).max(1));
        previous = halve(&previous, size, next, &decode, content);
        size = next;
        match (cutoff, wanted) {
            // The next level is averaged from the plain alpha, not from this.
            (Some(cutoff), Some(wanted)) => {
                let scale = alpha_scale(&previous, cutoff, wanted);
                levels.extend(previous.chunks_exact(4).flat_map(|texel| {
                    let alpha = byte(f32::from(texel[3]) / 255.0 * scale);
                    [texel[0], texel[1], texel[2], alpha]
                }));
            }
            _ => levels.extend_from_slice(&previous),
        }
    }
    levels
}

/// Each byte of a color channel as the number to average.
fn decoder(content: MipContent) -> [f32; 256] {
    std::array::from_fn(|value| {
        let value = f32::from(u8::try_from(value).unwrap_or(u8::MAX)) / 255.0;
        match content {
            MipContent::Data => value,
            MipContent::Color { .. } if value <= 0.040_45 => value / 12.92,
            MipContent::Color { .. } => ((value + 0.055) / 1.055).powf(2.4),
        }
    })
}

fn encode(value: f32, content: MipContent) -> u8 {
    byte(match content {
        MipContent::Data => value,
        MipContent::Color { .. } if value <= 0.003_130_8 => value * 12.92,
        MipContent::Color { .. } => 1.055 * value.powf(1.0 / 2.4) - 0.055,
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn halve(
    rgba: &[u8],
    from: [usize; 2],
    to: [usize; 2],
    decode: &[f32; 256],
    content: MipContent,
) -> Vec<u8> {
    // A cut-out texel's color is never seen, so it must not tint its neighbors.
    let cut_out = matches!(content, MipContent::Color { cutoff: Some(_) });
    let (columns, rows) = (spans(from[0], to[0]), spans(from[1], to[1]));
    let mut out = Vec::with_capacity(to[0] * to[1] * 4);
    for row in &rows {
        for column in &columns {
            let (mut plain, mut seen) = ([0.0_f32; 3], [0.0_f32; 3]);
            let (mut alpha, mut area) = (0.0, 0.0);
            for &(y, height) in row {
                for &(x, width) in column {
                    let texel = &rgba[(y * from[0] + x) * 4..][..4];
                    let weight = width * height;
                    let opacity = f32::from(texel[3]) / 255.0 * weight;
                    for channel in 0..3 {
                        let value = decode[usize::from(texel[channel])];
                        plain[channel] += value * weight;
                        seen[channel] += value * opacity;
                    }
                    alpha += opacity;
                    area += weight;
                }
            }
            let (sum, total) = if cut_out && alpha > 0.0 {
                (seen, alpha)
            } else {
                (plain, area)
            };
            out.extend(sum.map(|value| encode(value / total, content)));
            out.push(byte(alpha / area));
        }
    }
    out
}

/// The source texels each smaller texel covers, and how much of each. A side
/// that is not even shares its middle texels rather than dropping the last.
#[allow(clippy::cast_precision_loss)]
fn spans(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    (0..to)
        .map(|index| {
            // In units of 1 / `to` of a source texel, to stay exact.
            let (start, end) = (index * from, (index + 1) * from);
            (start / to..end.div_ceil(to))
                .map(|texel| {
                    let covered = end.min((texel + 1) * to) - start.max(texel * to);
                    (texel, covered as f32 / to as f32)
                })
                .collect()
        })
        .collect()
}

/// The share of texels the material keeps.
#[allow(clippy::cast_precision_loss)]
fn coverage(rgba: &[u8], cutoff: f32, scale: f32) -> f32 {
    let kept = rgba
        .chunks_exact(4)
        .filter(|texel| f32::from(texel[3]) / 255.0 * scale >= cutoff)
        .count();
    kept as f32 / (rgba.len() / 4) as f32
}

/// What to multiply alpha by so that as much is kept as at full size. Averaged
/// alpha falls below the cutoff first where a shape is thinnest, so leaves and
/// grates would otherwise dissolve with distance.
fn alpha_scale(rgba: &[u8], cutoff: f32, wanted: f32) -> f32 {
    let (mut low, mut high) = (0.0, 8.0);
    for _ in 0..12 {
        let middle = f32::midpoint(low, high);
        if coverage(rgba, cutoff, middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLOR: MipContent = MipContent::Color { cutoff: None };

    fn level(chain: &[u8], width: u32, height: u32, wanted: u32) -> &[u8] {
        let size = |level: u32| ((width >> level).max(1) * (height >> level).max(1) * 4) as usize;
        let start: usize = (0..wanted).map(size).sum();
        &chain[start..start + size(wanted)]
    }

    #[test]
    fn a_chain_goes_down_to_one_texel() {
        for (width, height, levels) in [(1, 1, 1), (2, 2, 2), (128, 128, 8), (5, 3, 3), (1, 6, 3)] {
            assert_eq!(level_count(width, height), levels, "{width}x{height}");
            let source = vec![90; (width * height * 4) as usize];
            let chain = chain(width, height, &source, COLOR);
            let texels: u32 = (0..levels)
                .map(|level| (width >> level).max(1) * (height >> level).max(1))
                .sum();
            assert_eq!(chain.len(), texels as usize * 4, "{width}x{height}");
            assert!(chain.iter().all(|&value| value == 90), "a flat color stays");
        }
    }

    #[test]
    fn color_averages_as_light_and_data_as_numbers() {
        let checker = [0, 0, 0, 255, 255, 255, 255, 255];
        assert_eq!(chain(2, 1, &checker, COLOR)[8..], [188, 188, 188, 255]);
        assert_eq!(
            chain(2, 1, &checker, MipContent::Data)[8..],
            [128, 128, 128, 255]
        );
    }

    #[test]
    fn an_odd_side_counts_every_texel_once() {
        let stripes = [0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255];
        assert_eq!(chain(3, 1, &stripes, MipContent::Data)[12..15], [85; 3]);
    }

    #[test]
    fn a_cut_out_keeps_its_color_and_its_coverage() {
        // One green texel in four, on transparent red: a sparse leaf.
        let source: Vec<u8> = (0..16 * 16)
            .flat_map(|index| {
                if index % 2 == 0 && (index / 16) % 2 == 0 {
                    [0, 200, 0, 255]
                } else {
                    [255, 0, 0, 0]
                }
            })
            .collect();
        let cut = MipContent::Color { cutoff: Some(0.5) };
        let made = chain(16, 16, &source, cut);
        for wanted in 1..level_count(16, 16) {
            let texels = level(&made, 16, 16, wanted);
            assert!(
                texels
                    .chunks_exact(4)
                    .all(|texel| texel[..3] == [0, 200, 0])
            );
            assert!(coverage(texels, 0.5, 1.0) >= 0.25, "level {wanted}");
        }
        // A material that cuts nothing out shows every texel's color.
        assert!(chain(16, 16, &source, COLOR)[16 * 16 * 4] > 200);
    }
}
