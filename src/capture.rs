//! The Capture bitmap and the exact crop of the rectangle the user delimits.

/// A screen area captured in physical pixels, top-down RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The rectangle that gets OCR'd, in Capture pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The drag between two physical points, sorted and clamped to the bitmap.
/// A click with no area is no Capture at all.
pub fn clamp_rect(width: u32, height: u32, start: (i32, i32), end: (i32, i32)) -> Option<Rect> {
    if width == 0 || height == 0 {
        return None;
    }
    let right = width as i32;
    let bottom = height as i32;
    let x0 = start.0.min(end.0).clamp(0, right);
    let x1 = start.0.max(end.0).clamp(0, right);
    let y0 = start.1.min(end.1).clamp(0, bottom);
    let y1 = start.1.max(end.1).clamp(0, bottom);
    (x1 > x0 && y1 > y0).then_some(Rect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    })
}

/// Copies the delimited rows, one row at a time, so the crop is exactly the rectangle.
pub fn crop(capture: &Capture, rect: Rect) -> Option<Capture> {
    let ends_x = rect.x.checked_add(rect.width)?;
    let ends_y = rect.y.checked_add(rect.height)?;
    if rect.width == 0
        || rect.height == 0
        || ends_x > capture.width
        || ends_y > capture.height
        || capture.rgba.len() != capture.width as usize * capture.height as usize * 4
    {
        return None;
    }
    let stride = capture.width as usize * 4;
    let row_bytes = rect.width as usize * 4;
    let mut rgba = Vec::with_capacity(row_bytes * rect.height as usize);
    for row in rect.y..ends_y {
        let start = row as usize * stride + rect.x as usize * 4;
        rgba.extend_from_slice(&capture.rgba[start..start + row_bytes]);
    }
    Some(Capture {
        width: rect.width,
        height: rect.height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::{clamp_rect, crop, Capture, Rect};

    fn grid() -> Capture {
        // 4x3, one distinct red value per pixel: 10, 20, 30, ...
        let mut rgba = Vec::new();
        for index in 0..12u8 {
            rgba.extend_from_slice(&[index.saturating_mul(10), 0, 0, 255]);
        }
        Capture {
            width: 4,
            height: 3,
            rgba,
        }
    }

    #[test]
    fn a_drag_in_either_direction_yields_the_same_rect() {
        let down_right = clamp_rect(100, 80, (10, 20), (40, 60)).expect("rect");
        let up_left = clamp_rect(100, 80, (40, 60), (10, 20)).expect("rect");

        assert_eq!(down_right, up_left);
        assert_eq!(
            down_right,
            Rect {
                x: 10,
                y: 20,
                width: 30,
                height: 40
            }
        );
    }

    #[test]
    fn a_drag_past_the_screen_edges_is_clamped_to_the_bitmap() {
        let rect = clamp_rect(100, 80, (-30, -5), (140, 90)).expect("rect");

        assert_eq!(
            rect,
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 80
            }
        );
    }

    #[test]
    fn a_click_without_area_is_no_capture() {
        assert_eq!(clamp_rect(100, 80, (10, 10), (10, 10)), None);
        assert_eq!(clamp_rect(100, 80, (10, 10), (10, 40)), None);
        assert_eq!(clamp_rect(100, 80, (10, 10), (40, 10)), None);
        assert_eq!(clamp_rect(0, 80, (0, 0), (10, 10)), None);
    }

    #[test]
    fn the_crop_is_exactly_the_delimited_rectangle() {
        let cropped = crop(
            &grid(),
            Rect {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            },
        )
        .expect("crop");

        assert_eq!((cropped.width, cropped.height), (2, 2));
        let reds: Vec<u8> = cropped.rgba.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(reds, [50, 60, 90, 100], "one row at a time, in order");
    }

    #[test]
    fn a_crop_outside_the_bitmap_is_refused() {
        let full = Rect {
            x: 0,
            y: 0,
            width: 4,
            height: 3,
        };
        assert!(crop(&grid(), full).is_some());
        assert_eq!(
            crop(
                &grid(),
                Rect {
                    x: 3,
                    y: 0,
                    width: 2,
                    height: 1
                }
            ),
            None
        );
        assert_eq!(
            crop(
                &grid(),
                Rect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 1
                }
            ),
            None
        );
        assert_eq!(
            crop(
                &Capture {
                    width: 4,
                    height: 3,
                    rgba: vec![0; 4],
                },
                full
            ),
            None,
            "a truncated buffer is not a Capture"
        );
    }
}
