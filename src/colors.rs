/// A color from the CSS named color list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedColor {
    pub name: &'static str,
    pub hex: &'static str,
}

/// The 148 CSS named colors, English-only, with their canonical hex values.
#[rustfmt::skip]
pub static NAMED_COLORS: &[NamedColor] = &[
    NamedColor { name: "aliceblue", hex: "#f0f8ff" },
    NamedColor { name: "antiquewhite", hex: "#faebd7" },
    NamedColor { name: "aqua", hex: "#00ffff" },
    NamedColor { name: "aquamarine", hex: "#7fffd4" },
    NamedColor { name: "azure", hex: "#f0ffff" },
    NamedColor { name: "beige", hex: "#f5f5dc" },
    NamedColor { name: "bisque", hex: "#ffe4c4" },
    NamedColor { name: "black", hex: "#000000" },
    NamedColor { name: "blanchedalmond", hex: "#ffebcd" },
    NamedColor { name: "blue", hex: "#0000ff" },
    NamedColor { name: "blueviolet", hex: "#8a2be2" },
    NamedColor { name: "brown", hex: "#a52a2a" },
    NamedColor { name: "burlywood", hex: "#deb887" },
    NamedColor { name: "cadetblue", hex: "#5f9ea0" },
    NamedColor { name: "chartreuse", hex: "#7fff00" },
    NamedColor { name: "chocolate", hex: "#d2691e" },
    NamedColor { name: "coral", hex: "#ff7f50" },
    NamedColor { name: "cornflowerblue", hex: "#6495ed" },
    NamedColor { name: "cornsilk", hex: "#fff8dc" },
    NamedColor { name: "crimson", hex: "#dc143c" },
    NamedColor { name: "cyan", hex: "#00ffff" },
    NamedColor { name: "darkblue", hex: "#00008b" },
    NamedColor { name: "darkcyan", hex: "#008b8b" },
    NamedColor { name: "darkgoldenrod", hex: "#b8860b" },
    NamedColor { name: "darkgray", hex: "#a9a9a9" },
    NamedColor { name: "darkgreen", hex: "#006400" },
    NamedColor { name: "darkgrey", hex: "#a9a9a9" },
    NamedColor { name: "darkkhaki", hex: "#bdb76b" },
    NamedColor { name: "darkmagenta", hex: "#8b008b" },
    NamedColor { name: "darkolivegreen", hex: "#556b2f" },
    NamedColor { name: "darkorange", hex: "#ff8c00" },
    NamedColor { name: "darkorchid", hex: "#9932cc" },
    NamedColor { name: "darkred", hex: "#8b0000" },
    NamedColor { name: "darksalmon", hex: "#e9967a" },
    NamedColor { name: "darkseagreen", hex: "#8fbc8f" },
    NamedColor { name: "darkslateblue", hex: "#483d8b" },
    NamedColor { name: "darkslategray", hex: "#2f4f4f" },
    NamedColor { name: "darkslategrey", hex: "#2f4f4f" },
    NamedColor { name: "darkturquoise", hex: "#00ced1" },
    NamedColor { name: "darkviolet", hex: "#9400d3" },
    NamedColor { name: "deeppink", hex: "#ff1493" },
    NamedColor { name: "deepskyblue", hex: "#00bfff" },
    NamedColor { name: "dimgray", hex: "#696969" },
    NamedColor { name: "dimgrey", hex: "#696969" },
    NamedColor { name: "dodgerblue", hex: "#1e90ff" },
    NamedColor { name: "firebrick", hex: "#b22222" },
    NamedColor { name: "floralwhite", hex: "#fffaf0" },
    NamedColor { name: "forestgreen", hex: "#228b22" },
    NamedColor { name: "fuchsia", hex: "#ff00ff" },
    NamedColor { name: "gainsboro", hex: "#dcdcdc" },
    NamedColor { name: "ghostwhite", hex: "#f8f8ff" },
    NamedColor { name: "gold", hex: "#ffd700" },
    NamedColor { name: "goldenrod", hex: "#daa520" },
    NamedColor { name: "gray", hex: "#808080" },
    NamedColor { name: "green", hex: "#008000" },
    NamedColor { name: "greenyellow", hex: "#adff2f" },
    NamedColor { name: "grey", hex: "#808080" },
    NamedColor { name: "honeydew", hex: "#f0fff0" },
    NamedColor { name: "hotpink", hex: "#ff69b4" },
    NamedColor { name: "indianred", hex: "#cd5c5c" },
    NamedColor { name: "indigo", hex: "#4b0082" },
    NamedColor { name: "ivory", hex: "#fffff0" },
    NamedColor { name: "khaki", hex: "#f0e68c" },
    NamedColor { name: "lavender", hex: "#e6e6fa" },
    NamedColor { name: "lavenderblush", hex: "#fff0f5" },
    NamedColor { name: "lawngreen", hex: "#7cfc00" },
    NamedColor { name: "lemonchiffon", hex: "#fffacd" },
    NamedColor { name: "lightblue", hex: "#add8e6" },
    NamedColor { name: "lightcoral", hex: "#f08080" },
    NamedColor { name: "lightcyan", hex: "#e0ffff" },
    NamedColor { name: "lightgoldenrodyellow", hex: "#fafad2" },
    NamedColor { name: "lightgray", hex: "#d3d3d3" },
    NamedColor { name: "lightgreen", hex: "#90ee90" },
    NamedColor { name: "lightgrey", hex: "#d3d3d3" },
    NamedColor { name: "lightpink", hex: "#ffb6c1" },
    NamedColor { name: "lightsalmon", hex: "#ffa07a" },
    NamedColor { name: "lightseagreen", hex: "#20b2aa" },
    NamedColor { name: "lightskyblue", hex: "#87cefa" },
    NamedColor { name: "lightslategray", hex: "#778899" },
    NamedColor { name: "lightslategrey", hex: "#778899" },
    NamedColor { name: "lightsteelblue", hex: "#b0c4de" },
    NamedColor { name: "lightyellow", hex: "#ffffe0" },
    NamedColor { name: "lime", hex: "#00ff00" },
    NamedColor { name: "limegreen", hex: "#32cd32" },
    NamedColor { name: "linen", hex: "#faf0e6" },
    NamedColor { name: "magenta", hex: "#ff00ff" },
    NamedColor { name: "maroon", hex: "#800000" },
    NamedColor { name: "mediumaquamarine", hex: "#66cdaa" },
    NamedColor { name: "mediumblue", hex: "#0000cd" },
    NamedColor { name: "mediumorchid", hex: "#ba55d3" },
    NamedColor { name: "mediumpurple", hex: "#9370db" },
    NamedColor { name: "mediumseagreen", hex: "#3cb371" },
    NamedColor { name: "mediumslateblue", hex: "#7b68ee" },
    NamedColor { name: "mediumspringgreen", hex: "#00fa9a" },
    NamedColor { name: "mediumturquoise", hex: "#48d1cc" },
    NamedColor { name: "mediumvioletred", hex: "#c71585" },
    NamedColor { name: "midnightblue", hex: "#191970" },
    NamedColor { name: "mintcream", hex: "#f5fffa" },
    NamedColor { name: "mistyrose", hex: "#ffe4e1" },
    NamedColor { name: "moccasin", hex: "#ffe4b5" },
    NamedColor { name: "navajowhite", hex: "#ffdead" },
    NamedColor { name: "navy", hex: "#000080" },
    NamedColor { name: "oldlace", hex: "#fdf5e6" },
    NamedColor { name: "olive", hex: "#808000" },
    NamedColor { name: "olivedrab", hex: "#6b8e23" },
    NamedColor { name: "orange", hex: "#ffa500" },
    NamedColor { name: "orangered", hex: "#ff4500" },
    NamedColor { name: "orchid", hex: "#da70d6" },
    NamedColor { name: "palegoldenrod", hex: "#eee8aa" },
    NamedColor { name: "palegreen", hex: "#98fb98" },
    NamedColor { name: "paleturquoise", hex: "#afeeee" },
    NamedColor { name: "palevioletred", hex: "#db7093" },
    NamedColor { name: "papayawhip", hex: "#ffefd5" },
    NamedColor { name: "peachpuff", hex: "#ffdab9" },
    NamedColor { name: "peru", hex: "#cd853f" },
    NamedColor { name: "pink", hex: "#ffc0cb" },
    NamedColor { name: "plum", hex: "#dda0dd" },
    NamedColor { name: "powderblue", hex: "#b0e0e6" },
    NamedColor { name: "purple", hex: "#800080" },
    NamedColor { name: "rebeccapurple", hex: "#663399" },
    NamedColor { name: "red", hex: "#ff0000" },
    NamedColor { name: "rosybrown", hex: "#bc8f8f" },
    NamedColor { name: "royalblue", hex: "#4169e1" },
    NamedColor { name: "saddlebrown", hex: "#8b4513" },
    NamedColor { name: "salmon", hex: "#fa8072" },
    NamedColor { name: "sandybrown", hex: "#f4a460" },
    NamedColor { name: "seagreen", hex: "#2e8b57" },
    NamedColor { name: "seashell", hex: "#fff5ee" },
    NamedColor { name: "sienna", hex: "#a0522d" },
    NamedColor { name: "silver", hex: "#c0c0c0" },
    NamedColor { name: "skyblue", hex: "#87ceeb" },
    NamedColor { name: "slateblue", hex: "#6a5acd" },
    NamedColor { name: "slategray", hex: "#708090" },
    NamedColor { name: "slategrey", hex: "#708090" },
    NamedColor { name: "snow", hex: "#fffafa" },
    NamedColor { name: "springgreen", hex: "#00ff7f" },
    NamedColor { name: "steelblue", hex: "#4682b4" },
    NamedColor { name: "tan", hex: "#d2b48c" },
    NamedColor { name: "teal", hex: "#008080" },
    NamedColor { name: "thistle", hex: "#d8bfd8" },
    NamedColor { name: "tomato", hex: "#ff6347" },
    NamedColor { name: "turquoise", hex: "#40e0d0" },
    NamedColor { name: "violet", hex: "#ee82ee" },
    NamedColor { name: "wheat", hex: "#f5deb3" },
    NamedColor { name: "white", hex: "#ffffff" },
    NamedColor { name: "whitesmoke", hex: "#f5f5f5" },
    NamedColor { name: "yellow", hex: "#ffff00" },
    NamedColor { name: "yellowgreen", hex: "#9acd32" },
];

/// A color result: the display name and the HEX value to copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorHit {
    pub name: String,
    pub hex: String,
}

/// Normalizes `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` to lowercase,
/// expanding the short forms.
pub fn normalize_hex(query: &str) -> Option<String> {
    let digits = query.trim().strip_prefix('#')?;
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits = digits.to_ascii_lowercase();
    let expanded: String = match digits.len() {
        3 | 4 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => digits,
        _ => return None,
    };
    Some(format!("#{expanded}"))
}

/// The RGB components of a normalized hex color, ignoring alpha.
pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() < 6 || !digits.is_ascii() {
        return None;
    }
    let component = |range: std::ops::Range<usize>| u8::from_str_radix(&digits[range], 16).ok();
    Some((component(0..2)?, component(2..4)?, component(4..6)?))
}

/// Finds colors by English name or hex value, exact names first.
pub fn search(query: &str, limit: usize) -> Vec<ColorHit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    if let Some(hex) = normalize_hex(query) {
        return vec![ColorHit {
            name: hex.clone(),
            hex,
        }];
    }

    // CSS names have no spaces, so "light blue" is read as "lightblue".
    let needle: String = query.to_ascii_lowercase().split_whitespace().collect();
    let mut hits: Vec<(u8, usize, &NamedColor)> = NAMED_COLORS
        .iter()
        .enumerate()
        .filter_map(|(index, color)| {
            let score = if color.name == needle {
                0
            } else if color.name.starts_with(&needle) {
                1
            } else if color.name.contains(&needle) {
                2
            } else {
                return None;
            };
            Some((score, index, color))
        })
        .collect();
    hits.sort_by_key(|(score, index, _)| (*score, *index));
    hits.into_iter()
        .take(limit)
        .map(|(_, _, color)| ColorHit {
            name: color.name.to_string(),
            hex: color.hex.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{normalize_hex, rgb, search, NAMED_COLORS};

    #[test]
    fn the_css_named_color_list_is_complete() {
        assert_eq!(NAMED_COLORS.len(), 148);
    }

    #[test]
    fn names_search_case_and_space_insensitively() {
        let hits = search("Light Blue", 5);

        assert_eq!(hits[0].name, "lightblue");
        assert_eq!(hits[0].hex, "#add8e6");
    }

    #[test]
    fn an_exact_name_ranks_before_longer_names() {
        let hits = search("blue", 3);

        assert_eq!(hits[0].name, "blue");
        assert_eq!(hits[0].hex, "#0000ff");
        assert_eq!(hits[1].name, "blueviolet");
    }

    #[test]
    fn unknown_names_return_no_hits() {
        assert!(search("notacolor", 5).is_empty());
    }

    #[test]
    fn short_hex_expands_and_lowercases() {
        assert_eq!(normalize_hex("#3B8"), Some("#33bb88".to_string()));
        assert_eq!(normalize_hex("#FFF"), Some("#ffffff".to_string()));
        assert_eq!(normalize_hex("#3b82f6"), Some("#3b82f6".to_string()));
        assert_eq!(normalize_hex("#3b82f6ff"), Some("#3b82f6ff".to_string()));
        assert_eq!(normalize_hex("red"), None);
        assert_eq!(normalize_hex("#ggg"), None);
    }

    #[test]
    fn a_hex_query_searches_as_one_normalized_hit() {
        let hits = search("#3B8", 5);

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].hex, "#33bb88");
    }

    #[test]
    fn rgb_reads_the_hex_components() {
        assert_eq!(rgb("#3b82f6"), Some((0x3b, 0x82, 0xf6)));
        assert_eq!(rgb("#ff0000"), Some((255, 0, 0)));
        assert_eq!(rgb("#3b82f6ff"), Some((0x3b, 0x82, 0xf6)));
        assert_eq!(rgb("red"), None);
    }
}
