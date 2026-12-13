//! The Loupe: when its magnified view may appear, the HEX the color
//! picker copies, and where the lens sits on screen. The screen capture
//! and the actual window moving live in `desktop`.

use crate::selection::{Point, UiaRead};
use crate::WorkArea;

/// Top-left corner that centers a `width`×`height` window on `at`,
/// clamped fully inside `area` (the work area of the monitor holding
/// `at`). The point leaves the exact center only when clamped at an edge.
pub fn centered_position(at: Point, width: i32, height: i32, area: WorkArea) -> (i32, i32) {
    // i64 throughout: extreme points and sizes clamp instead of overflowing.
    let clamp = |value: i64, low: i32, high: i64| {
        value
            .clamp(i64::from(low), high)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    };
    let right =
        (i64::from(area.x) + i64::from(area.width) - i64::from(width)).max(i64::from(area.x));
    let bottom =
        (i64::from(area.y) + i64::from(area.height) - i64::from(height)).max(i64::from(area.y));
    (
        clamp(i64::from(at.x) - i64::from(width) / 2, area.x, right),
        clamp(i64::from(at.y) - i64::from(height) / 2, area.y, bottom),
    )
}

/// True when the UI Automation probe confirmed selectable text at the point.
pub fn text_confirmed(read: &UiaRead) -> bool {
    matches!(read, UiaRead::Text(_))
}

/// The exact pixel color as lowercase `#rrggbb`.
pub fn hex(pixel: (u8, u8, u8)) -> String {
    let (red, green, blue) = pixel;
    format!("#{red:02x}{green:02x}{blue:02x}")
}

#[cfg(test)]
mod tests {
    use super::{centered_position, hex, text_confirmed};
    use crate::selection::{Point, UiaRead};
    use crate::WorkArea;

    fn area(x: i32, y: i32, width: u32, height: u32) -> WorkArea {
        WorkArea {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn the_loupe_is_centered_on_the_cursor_point() {
        let primary = area(0, 0, 1920, 1080);
        // Even size: the cursor sits at the exact centre of the window.
        assert_eq!(
            centered_position(Point { x: 500, y: 400 }, 120, 120, primary),
            (440, 340)
        );
        // Odd size: half a pixel is unrepresentable; the centre rounds down.
        assert_eq!(
            centered_position(Point { x: 500, y: 400 }, 123, 123, primary),
            (439, 339)
        );
    }

    #[test]
    fn the_loupe_stays_fully_inside_the_work_area_at_every_edge() {
        let primary = area(0, 0, 1920, 1080);
        let size = 120;
        assert_eq!(
            centered_position(Point { x: 10, y: 400 }, size, size, primary),
            (0, 340),
            "left edge"
        );
        assert_eq!(
            centered_position(Point { x: 1910, y: 400 }, size, size, primary),
            (1800, 340),
            "right edge"
        );
        assert_eq!(
            centered_position(Point { x: 500, y: 10 }, size, size, primary),
            (440, 0),
            "top edge"
        );
        assert_eq!(
            centered_position(Point { x: 500, y: 1070 }, size, size, primary),
            (440, 960),
            "bottom edge"
        );
        assert_eq!(
            centered_position(Point { x: 0, y: 0 }, size, size, primary),
            (0, 0),
            "top-left corner"
        );
        assert_eq!(
            centered_position(Point { x: 1919, y: 1079 }, size, size, primary),
            (1800, 960),
            "bottom-right corner"
        );
    }

    #[test]
    fn the_loupe_clamps_against_the_non_primary_monitor_holding_the_point() {
        // A second display to the right of the primary one.
        let right_monitor = area(1920, 0, 1920, 1080);
        assert_eq!(
            centered_position(Point { x: 3000, y: 540 }, 120, 120, right_monitor),
            (2940, 480),
            "centred on the second monitor"
        );
        assert_eq!(
            centered_position(Point { x: 1930, y: 540 }, 120, 120, right_monitor),
            (1920, 480),
            "clamped to the second monitor's left edge, not the primary's"
        );

        // A display to the left, at negative coordinates.
        let left_monitor = area(-1920, 0, 1920, 1080);
        assert_eq!(
            centered_position(Point { x: -1000, y: 500 }, 120, 120, left_monitor),
            (-1060, 440)
        );
        assert_eq!(
            centered_position(Point { x: -10, y: 500 }, 120, 120, left_monitor),
            (-120, 440),
            "clamped to the second monitor's right edge"
        );
    }

    #[test]
    fn centered_position_does_not_overflow_at_i32_min() {
        let primary = area(0, 0, 1920, 1080);
        assert_eq!(
            centered_position(
                Point {
                    x: i32::MIN,
                    y: i32::MIN
                },
                120,
                120,
                primary
            ),
            (0, 0),
            "an extreme point clamps to the work area instead of overflowing"
        );
    }

    #[test]
    fn only_selectable_text_under_the_cursor_confirms_the_loupe() {
        assert!(text_confirmed(&UiaRead::Text("text".to_string())));
        assert!(
            text_confirmed(&UiaRead::Text(String::new())),
            "an empty text pattern still means text is selectable"
        );
        for read in [UiaRead::NoSelection, UiaRead::Password, UiaRead::Terminal] {
            assert!(!text_confirmed(&read), "{read:?}");
        }
    }

    #[test]
    fn hex_is_lowercase_and_always_six_digits() {
        assert_eq!(hex((0x12, 0x34, 0x56)), "#123456");
        assert_eq!(hex((0, 0, 0)), "#000000");
        assert_eq!(hex((255, 255, 255)), "#ffffff");
    }
}
