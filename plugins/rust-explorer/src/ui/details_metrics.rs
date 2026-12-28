//! Details row geometry in physical pixels. ListView adds one pixel after the state image.
use super::*;

fn state_height(dip: i32, scale: f32, modern: bool) -> i32 {
    if !modern { return (dip as f32 * scale).round() as i32; }
    ((dip as f32 * scale).floor() as i32 - 1).max(1)
}

pub(crate) fn details_image_height() -> i32 {
    state_height(compact::cur().details_row_h, SCALE.get(), crate::windows11())
}

pub(crate) fn details_pitch() -> i32 {
    details_image_height() + i32::from(crate::windows11())
}

pub(crate) fn header_ink() -> u32 {
    if winrust_common::style::style().light() { winrust_common::style::rgb(76, 96, 122) }
    else { pal().dim }
}

#[test]
fn modern_pitch_keeps_fractional_scales_from_drifting() {
    for (dpi, expected) in [(96, 30), (120, 37), (144, 45), (168, 52), (192, 60)] {
        let scale = dpi as f32 / 96.0;
        assert_eq!(state_height(30, scale, true) + 1, expected);
        assert_eq!(state_height(24, scale, true) + 1, 24 * dpi / 96);
        assert_eq!(state_height(40, scale, false), 40 * dpi / 96);
    }
}
