//! The colours and the sizes of one frame, worked out from the active palette,
//! the text size and the size of the window.

use crate::engine::document::object::Colour;
use crate::engine::render::aim::Glass;
use colony_ui::theme::{
    ColorExt, active_palette, contrast_on, contrast_ratio, effective_accent, is_high_contrast,
};
use colony_ui::{Typography, is_dyslexia_font};
use iced::{Color, Size};

/// The window that the sizes are written for.
pub const DRAWN_FOR: Size = Size::new(1160.0, 560.0);
/// Nothing is cut above this size.
pub const SMALLEST: Size = Size::new(420.0, 320.0);
/// A larger window enlarges the controls a little. They lie over a picture, so
/// not as much as the window.
const LARGEST: f32 = 1.25;

/// The bar and the panels are dark glass in every theme: they lie over pictures
/// that can have any colour. The theme gives the glass its tint, the accent,
/// and everything that is not over a picture.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub typo: Typography,
    /// The enlargement of what holds no words.
    pub zoom: f32,
    /// High contrast.
    pub strong: bool,

    /// Around a picture, and behind the first screen.
    pub ground: Color,
    pub heading: Color,
    pub muted: Color,
    pub line: Color,
    pub error: Color,

    pub glass: Color,
    pub glass_ink: Color,
    pub glass_muted: Color,
    pub glass_line: Color,
    pub glass_error: Color,

    pub accent: Color,
    /// On the accent.
    pub accent_ink: Color,
    /// The accent on the white of the button that ends the work.
    pub accent_on_white: Color,
    /// The accent on the glass.
    pub accent_on_glass: Color,
}

/// How much of what is behind the glass it hides.
const GLASS: f32 = 0.95;

impl Look {
    pub fn current(window: Size) -> Self {
        let palette = active_palette();
        let ground = palette.bg_primary;
        let strong = is_high_contrast();
        let zoom = (window.width / DRAWN_FOR.width)
            .min(window.height / DRAWN_FOR.height)
            .clamp(1.0, LARGEST);
        let mut typo = typography();
        typo.scale *= zoom;

        let accent = effective_accent();
        let light = ground.is_light();
        let glass = if light {
            mix(Color::from_rgb8(13, 16, 15), accent, 0.07)
        } else {
            mix(ground, Color::BLACK, 0.45)
        };
        // What is behind it shows a little: a white page makes it lighter.
        let glass_over_white = mix(glass, Color::WHITE, if strong { 0.0 } else { 1.0 - GLASS });
        let end = if light { Color::BLACK } else { Color::WHITE };
        let heading = mix(palette.text_primary, end, if strong { 0.9 } else { 0.35 });
        let floor = if strong { 7.0 } else { 4.5 };
        Self {
            typo,
            zoom,
            strong,
            ground,
            heading,
            muted: readable(palette.text_muted, ground, heading, floor),
            line: if strong {
                palette.text_muted
            } else {
                palette.border_subtle
            },
            error: readable(palette.error, ground, heading, floor),
            glass: Color {
                a: if strong { 1.0 } else { GLASS },
                ..glass
            },
            glass_ink: Color::WHITE,
            glass_muted: Color::from_rgb8(0xc4, 0xcb, 0xc7),
            glass_line: Color {
                a: if strong { 0.75 } else { 0.27 },
                ..Color::WHITE
            },
            glass_error: readable(palette.error, glass_over_white, Color::WHITE, floor),
            accent,
            accent_ink: if contrast_ratio(Color::WHITE, accent) >= if strong { 4.5 } else { 3.0 } {
                Color::WHITE
            } else {
                contrast_on(accent)
            },
            accent_on_white: readable(accent, Color::WHITE, Color::BLACK, 3.0),
            accent_on_glass: readable(
                accent,
                glass_over_white,
                Color::WHITE,
                if strong { 4.5 } else { 3.0 },
            ),
        }
    }

    /// What is on the glass, less present: for a bar that steps aside.
    pub fn faded(self, shown: f32) -> Self {
        let fade = |color: Color| color.scale_alpha(shown);
        Self {
            glass: fade(self.glass),
            glass_ink: fade(self.glass_ink),
            glass_line: fade(self.glass_line),
            accent: fade(self.accent),
            accent_ink: fade(self.accent_ink),
            accent_on_white: fade(self.accent_on_white),
            accent_on_glass: fade(self.accent_on_glass),
            ..self
        }
    }

    /// The same glass for what is drawn without iced, `scale` pixels in a
    /// point.
    pub fn in_pixels(&self, scale: f32) -> Glass {
        let colour = |color: Color| {
            let [red, green, blue, _] = color.into_rgba8();
            Colour([red, green, blue])
        };
        Glass {
            ground: self.glass.into_rgba8(),
            ink: Colour::WHITE,
            muted: colour(self.glass_muted),
            font: self.typo.regular,
            bold: self.typo.bold,
            warning: colour(self.glass_error),
            accent: colour(self.accent),
            on_accent: colour(self.accent_ink),
            pixels: scale,
            scale: scale * self.typo.scale,
        }
    }

    /// A length that follows the text: whatever holds words or stands beside
    /// them.
    pub fn px(&self, length: f32) -> f32 {
        length * self.typo.scale
    }

    /// A text size.
    pub fn sz(&self, size: f32) -> f32 {
        self.px(size).round()
    }
}

/// The fonts and the size that the user chose.
pub fn typography() -> Typography {
    let mut typo = Typography::current();
    if is_dyslexia_font() {
        // OpenDyslexic has one weight. Asked for a bold one, the text engine
        // takes another font.
        typo.bold = typo.regular;
        typo.medium = typo.regular;
    }
    typo
}

/// `color` mixed with a part of `other`, from 0 to 1.
pub fn mix(color: Color, other: Color, part: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * part;
    Color {
        r: blend(color.r, other.r),
        g: blend(color.g, other.g),
        b: blend(color.b, other.b),
        a: blend(color.a, other.a),
    }
}

/// Moves `color` towards `strong` until its contrast with the background
/// reaches `floor`: some palettes have pale colours.
fn readable(color: Color, background: Color, strong: Color, floor: f32) -> Color {
    (0u8..=20)
        .map(|step| mix(color, strong, f32::from(step) / 20.0))
        .find(|color| contrast_ratio(*color, background) >= floor)
        .unwrap_or(strong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::with_globals;
    use colony_ui::theme::{THEME_FAMILIES, set_active_theme};

    #[test]
    fn every_theme_stays_readable() {
        with_globals(|| {
            for (family, variant) in THEME_FAMILIES
                .iter()
                .flat_map(|family| family.variants.iter().map(move |v| (family.key, v.key)))
            {
                set_active_theme(family, variant);
                let look = Look::current(DRAWN_FOR);
                let glass = mix(look.glass, Color::WHITE, 1.0 - look.glass.a);
                let glass = Color { a: 1.0, ..glass };
                for (what, color, ground, floor) in [
                    ("names", look.heading, look.ground, 4.5),
                    ("sentences", look.muted, look.ground, 4.5),
                    ("errors", look.error, look.ground, 4.5),
                    ("bar", look.glass_ink, glass, 7.0),
                    ("bar, quiet", look.glass_muted, glass, 4.5),
                    ("bar, errors", look.glass_error, glass, 4.5),
                    ("the tool in use", look.accent_ink, look.accent, 3.0),
                    ("done", look.accent_on_white, Color::WHITE, 3.0),
                ] {
                    let contrast = contrast_ratio(color, ground);
                    assert!(
                        contrast >= floor,
                        "{family} {variant}: {what} has {contrast}"
                    );
                }
            }
        });
    }
}
