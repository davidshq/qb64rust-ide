//! The colors and the text size of the window. The three themes are in `themes.json`: what each changes in the library's
//! own light or dark theme. The names of the colors of code are the editor's.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode, ThemeRegistry};
use gpui_kit::{App, WindowAppearance, px};
use serde_json::Value;

use crate::settings::{Colors, Settings};

/// What each theme changes.
const THEMES: &str = include_str!("themes.json");

/// The size of the text that is no code beside a code of 1.
const PROSE: f32 = 16. / 13.;

/// Puts the members of `new` into `old`, those of an object inside it one by one.
fn put_in(old: &mut Value, new: &Value) {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, value) in new {
                put_in(old.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (old, new) => *old = new.clone(),
    }
}

/// The theme that `colors` means while the system looks like `system`.
fn theme(colors: Colors, system: WindowAppearance, cx: &App) -> anyhow::Result<ThemeConfig> {
    let (name, dark) = match colors {
        Colors::System if ThemeMode::from(system).is_dark() => ("dark", true),
        Colors::System | Colors::Light => ("light", false),
        Colors::Dark => ("dark", true),
        Colors::ClassicBlue => ("blue", true),
    };
    let registry = ThemeRegistry::global(cx);
    let base = if dark {
        registry.default_dark_theme()
    } else {
        registry.default_light_theme()
    };
    let mut config = serde_json::to_value(&**base)?;
    put_in(&mut config, &serde_json::from_str::<Value>(THEMES)?[name]);
    Ok(serde_json::from_value(config)?)
}

/// Gives every window the colors and the text size of the settings.
pub fn apply(settings: &Settings, system: WindowAppearance, cx: &mut App) {
    let config = theme(settings.colors, system, cx);
    Theme::update(cx, |theme| {
        // The file is part of the program, and a test reads all of it.
        if let Ok(config) = config {
            theme.apply_config(&Rc::new(config));
        }
        theme.mono_font_size = px(settings.text_size as f32);
    });
}

/// The size of the help's text, which grows with the code's.
pub fn prose_size(cx: &App) -> gpui_kit::Pixels {
    Theme::global(cx).mono_font_size * PROSE
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Hsla, Rgba, TestAppContext};

    /// The relative luminance of a color, as WCAG 2 defines it.
    fn luminance(color: Hsla) -> f32 {
        let Rgba { r, g, b, .. } = color.into();
        let linear = |part: f32| {
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    /// The contrast of two colors, from 1 to 21.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Every text can be read: 4.5 is WCAG 2's least contrast for normal text (level AA).
    #[gpui_kit::test]
    fn every_theme_can_be_read(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            for colors in [Colors::Light, Colors::Dark, Colors::ClassicBlue] {
                theme(colors, WindowAppearance::Light, cx).expect("the theme is whole");
                let settings = Settings {
                    colors,
                    ..Settings::default()
                };
                apply(&settings, WindowAppearance::Light, cx);
                let theme = Theme::global(cx);
                let style = &theme.highlight_theme.style;
                let paper = style.editor_background.expect("the code has a background");
                assert!(
                    contrast(paper, theme.background) < 1.01,
                    "{colors:?}: the code stands on the window's color"
                );
                let mut pairs = vec![
                    ("foreground", theme.foreground, theme.background),
                    ("muted", theme.muted_foreground, theme.background),
                    ("muted on muted", theme.muted_foreground, theme.popover),
                    ("popover", theme.popover_foreground, theme.popover),
                    ("primary", theme.primary_foreground, theme.primary),
                    ("danger", theme.danger, theme.background),
                    ("success", theme.success, theme.background),
                    ("warning", theme.warning, theme.background),
                    ("added", theme.cyan, theme.background),
                    ("conflict", theme.magenta, theme.background),
                    ("link", theme.link, theme.background),
                    ("tab", theme.tab_foreground, theme.tab_bar),
                    ("active tab", theme.tab_active_foreground, theme.tab_active),
                    ("code", style.editor_foreground.expect("the code has a color"), paper),
                ];
                for name in ["keyword", "function", "type", "string", "number", "comment", "preproc"] {
                    let color = theme.highlight_theme.style(name).and_then(|style| style.color);
                    pairs.push((name, color.unwrap_or_else(|| panic!("{colors:?}: no {name}")), paper));
                }
                for (name, text, paper) in pairs {
                    let found = contrast(text, paper);
                    assert!(found >= 4.5, "{colors:?}: {name} has a contrast of {found:.2}");
                }
            }
        });
    }

    #[gpui_kit::test]
    fn the_system_chooses_light_or_dark(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            for (system, dark) in [(WindowAppearance::Dark, true), (WindowAppearance::Light, false)] {
                apply(&Settings::default(), system, cx);
                assert_eq!(Theme::global(cx).is_dark(), dark);
            }
            let settings = Settings {
                colors: Colors::Light,
                text_size: 20,
                ..Settings::default()
            };
            apply(&settings, WindowAppearance::Dark, cx);
            assert!(!Theme::global(cx).is_dark());
            assert_eq!(Theme::global(cx).mono_font_size, px(20.));
        });
    }
}
