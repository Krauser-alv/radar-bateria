use crate::domain::{AppIcon, Appearance, Palette};
use tauri::image::Image;

const SIZE: usize = 32;
const STRIDE: usize = SIZE * SIZE * 4;
const ORIGINAL_ICONS: &[u8; STRIDE * 12] = include_bytes!("../icons/brand-icons.rgba");
const BACKGROUND: [u8; 3] = [16, 23, 34];
const EMERALD: [u8; 3] = [80, 226, 173];
const TITANIUM: [u8; 3] = [229, 233, 239];

static ICONS: [u8; STRIDE * 12] = {
    let mut icons = *ORIGINAL_ICONS;
    let source_range = (EMERALD[1] - BACKGROUND[1]) as u32;
    let mut offset = 0;
    while offset < STRIDE * 4 {
        // The blue icons share the same neutral background and frame. Comparing
        // matching pixels also finds faint accent edges in the original green icons.
        let blue = offset + STRIDE * 4;
        if icons[offset] != icons[blue]
            || icons[offset + 1] != icons[blue + 1]
            || icons[offset + 2] != icons[blue + 2]
        {
            let coverage = (icons[offset + 1] as u32).saturating_sub(BACKGROUND[1] as u32);
            let coverage = if coverage > source_range {
                source_range
            } else {
                coverage
            };

            // Interpolate each RGB channel before dividing so intermediate
            // coverage is preserved. Leave the alpha channel untouched.
            let mut channel = 0;
            while channel < 3 {
                let base = BACKGROUND[channel] as u32;
                let range = TITANIUM[channel] as u32 - base;
                icons[offset + channel] = (base + coverage * range / source_range) as u8;
                channel += 1;
            }
        }
        offset += 4;
    }
    icons
};

pub fn icon(appearance: &Appearance) -> Image<'static> {
    let palette = match appearance.palette {
        Palette::Titanium => 0,
        Palette::Blue => 1,
        Palette::Violet => 2,
    };
    let shape = match appearance.icon {
        AppIcon::Bolt => 0,
        AppIcon::Rings => 1,
        AppIcon::Sweep => 2,
        AppIcon::Hex => 3,
    };
    let offset = STRIDE * (palette * 4 + shape);
    Image::new(&ICONS[offset..offset + STRIDE], SIZE as u32, SIZE as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [AppIcon; 4] = [AppIcon::Bolt, AppIcon::Rings, AppIcon::Sweep, AppIcon::Hex];

    #[test]
    fn the_native_icons_match_each_color_and_shape_choice() {
        let mut seen = std::collections::BTreeSet::new();
        for palette in [Palette::Titanium, Palette::Blue, Palette::Violet] {
            for shape in SHAPES {
                let image = icon(&Appearance {
                    palette,
                    icon: shape,
                    ..Appearance::default()
                });
                assert_eq!(image.rgba().len(), STRIDE);
                assert!(seen.insert(image.rgba().to_vec()));
            }
        }
    }

    #[test]
    fn icon_rgba_titanium_accent_validation() {
        for (index, shape) in SHAPES.into_iter().enumerate() {
            let image = icon(&Appearance {
                palette: Palette::Titanium,
                icon: shape,
                ..Appearance::default()
            });
            let rgba = image.rgba();
            let original = &ORIGINAL_ICONS[STRIDE * index..STRIDE * (index + 1)];
            let blue = &ORIGINAL_ICONS[STRIDE * (4 + index)..STRIDE * (5 + index)];
            assert!(rgba.chunks_exact(4).any(|pixel| pixel[..3] == TITANIUM));
            assert!(!rgba.chunks_exact(4).any(|pixel| pixel[..3] == EMERALD));
            assert!(!rgba
                .chunks_exact(4)
                .any(|pixel| pixel[1] > pixel[0] && pixel[1] > pixel[2]));

            let mut faint_edge = false;
            let mut mid_tone = false;
            for ((pixel, original), blue) in rgba
                .chunks_exact(4)
                .zip(original.chunks_exact(4))
                .zip(blue.chunks_exact(4))
            {
                assert_eq!(pixel[3], original[3]);
                if original == blue {
                    assert_eq!(pixel, original);
                }
                match original[..3] {
                    [16, 25, 35] => {
                        assert_eq!(pixel[..3], [18, 25, 36]);
                        faint_edge = true;
                    }
                    [52, 138, 111] => {
                        assert_eq!(pixel[..3], [136, 141, 150]);
                        mid_tone = true;
                    }
                    _ => {}
                }
            }
            assert!(
                faint_edge && mid_tone,
                "Missing smoothed colors for {shape:?}"
            );
        }
    }

    #[test]
    fn blue_and_violet_icons_match_the_original_resource() {
        for (palette, index) in [(Palette::Blue, 1), (Palette::Violet, 2)] {
            for (shape_index, shape) in SHAPES.into_iter().enumerate() {
                let image = icon(&Appearance {
                    palette,
                    icon: shape,
                    ..Appearance::default()
                });
                let offset = STRIDE * (index * 4 + shape_index);
                assert_eq!(image.rgba(), &ORIGINAL_ICONS[offset..offset + STRIDE]);
            }
        }
    }
}
