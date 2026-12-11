//! The Loupe: when its magnified view may appear, and the HEX the color
//! picker copies. The screen capture and window placement live in `desktop`.

use crate::selection::UiaRead;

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
    use super::{hex, text_confirmed};
    use crate::selection::UiaRead;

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
