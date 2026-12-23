//! Where the window opens: at its first start in the middle of the screen, later where it was, and always with its
//! frame inside the part of the screen that the taskbar leaves free (design D14 of `files-and-session`).

use gpui_kit::{Bounds, Pixels, Size, point, px, size};

/// The size inside the frame on a screen with room for it.
const FIRST: (f32, f32) = (1100., 720.);

/// The room left for the frame: the borders at both sides, and the title bar with the lower border. gpui places the
/// area inside the frame, and Windows draws the frame around it: 16 by 39 on Windows 11.
const FRAME: (f32, f32) = (24., 48.);

/// The largest area inside the frame that fits in the free area `free`.
fn largest(free: Bounds<Pixels>) -> Size<Pixels> {
    size(
        (free.size.width - px(FRAME.0)).max(px(1.)),
        (free.size.height - px(FRAME.1)).max(px(1.)),
    )
}

/// The window's first place in the free area of the screen: in its middle, 1100 by 720 where that fits.
pub fn first(free: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::centered_at(free.center(), size(px(FIRST.0), px(FIRST.1)).min(&largest(free)))
}

/// The place `earlier` again, made smaller and moved as far as needed to lie in the screen its middle is on; `None`
/// when that is no screen of `screens`, as when the screen is no longer connected.
pub fn again(earlier: Bounds<Pixels>, screens: &[Bounds<Pixels>]) -> Option<Bounds<Pixels>> {
    let free = screens.iter().find(|free| free.contains(&earlier.center()))?;
    let size = earlier.size.min(&largest(*free));
    // gpui puts half of the frame's height above and half of its width at each side.
    let (left, top) = (free.left() + px(FRAME.0 / 2.), free.top() + px(FRAME.1 / 2.));
    let right = free.right() - px(FRAME.0 / 2.) - size.width;
    let bottom = free.bottom() - px(FRAME.1 / 2.) - size.height;
    Some(Bounds {
        origin: point(
            earlier.origin.x.min(right).max(left),
            earlier.origin.y.min(bottom).max(top),
        ),
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An area with this place and size.
    fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    /// `inside` with half of the frame at each side, which is how gpui places it.
    fn framed(inside: Bounds<Pixels>) -> Bounds<Pixels> {
        area(
            f32::from(inside.left()) - FRAME.0 / 2.,
            f32::from(inside.top()) - FRAME.1 / 2.,
            f32::from(inside.size.width) + FRAME.0,
            f32::from(inside.size.height) + FRAME.1,
        )
    }

    /// Whether `inner` lies wholly in `outer`.
    fn within(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
        inner.left() >= outer.left()
            && inner.top() >= outer.top()
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
    }

    /// A screen of 1214 by 651 with a taskbar of 48: the frame and all it holds are above the taskbar.
    #[test]
    fn a_small_screen_holds_the_whole_window() {
        let free = area(0., 0., 1214., 603.);
        let window = first(free);
        assert_eq!(window.size, size(px(1100.), px(555.)));
        assert!(within(framed(window), free), "{window:?}");
    }

    #[test]
    fn a_large_screen_gets_the_whole_size_in_its_middle() {
        let window = first(area(0., 0., 1920., 1040.));
        assert_eq!(window, area(410., 160., 1100., 720.));
    }

    #[test]
    fn an_earlier_place_is_used_again() {
        let screens = [area(0., 0., 1920., 1040.), area(1920., 0., 1280., 984.)];
        let earlier = area(2000., 100., 900., 600.);
        assert_eq!(again(earlier, &screens), Some(earlier));
    }

    #[test]
    fn a_place_on_a_missing_screen_is_not_used() {
        assert_eq!(
            again(area(2000., 100., 900., 600.), &[area(0., 0., 1920., 1040.)]),
            None
        );
    }

    /// A window larger than the screen it is on now, or partly outside it, is brought in.
    #[test]
    fn an_earlier_place_is_made_to_fit() {
        let free = area(0., 0., 1214., 603.);
        for earlier in [area(100., 50., 1900., 900.), area(900., 300., 600., 400.)] {
            let window = again(earlier, &[free]);
            assert!(window.is_none_or(|w| within(framed(w), free)), "{window:?}");
        }
        assert!(again(area(500., 250., 700., 400.), &[free]).is_some_and(|w| within(framed(w), free)));
    }
}
