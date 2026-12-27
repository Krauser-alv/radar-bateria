use crate::domain::{AppIcon, Appearance, Palette};
use tauri::image::Image;

const SIZE: usize = 32;
const STRIDE: usize = SIZE * SIZE * 4;
const ICONS: &[u8; STRIDE * 12] = include_bytes!("../icons/brand-icons.rgba");

pub fn icon(appearance: &Appearance) -> Image<'static> {
    let palette = match appearance.palette {
        Palette::Emerald => 0,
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

    #[test]
    fn the_native_icons_match_each_color_and_shape_choice() {
        let mut seen = std::collections::BTreeSet::new();
        for palette in [Palette::Emerald, Palette::Blue, Palette::Violet] {
            for shape in [AppIcon::Bolt, AppIcon::Rings, AppIcon::Sweep, AppIcon::Hex] {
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
}
