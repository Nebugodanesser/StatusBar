//! Vector gauge icons rendered into StatusNotifierItem ARGB32 pixmaps.

use tiny_skia::{FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Cpu,
    Memory,
    Disk,
}

impl MetricKind {
    pub fn id(self) -> &'static str {
        match self {
            MetricKind::Cpu => "statusbar-cpu",
            MetricKind::Memory => "statusbar-memory",
            MetricKind::Disk => "statusbar-disk",
        }
    }

    pub fn ordering_index(self) -> u32 {
        match self {
            MetricKind::Cpu => 10,
            MetricKind::Memory => 20,
            MetricKind::Disk => 30,
        }
    }
}

/// Panel sizes rendered for each gauge. Hosts pick the entry that matches the
/// panel scale (GNOME uses 16 px at 1x and 32 px at 2x).
const ICON_SIZES: [i32; 6] = [16, 22, 24, 32, 48, 64];

const DESIGN_SIZE: f32 = 64.0;

const BASE: (u8, u8, u8, u8) = (203, 214, 230, 245);
const BASELINE: (u8, u8, u8, u8) = (160, 175, 198, 235);
const WINDOW: (u8, u8, u8, u8) = (17, 22, 33, 242);

/// Gauge colour for a rounded percentage: green below 70 %, amber from 70 %,
/// red from 90 %.
pub fn level_color(percent: u8) -> (u8, u8, u8) {
    if percent >= 90 {
        (255, 82, 70)
    } else if percent >= 70 {
        (255, 184, 48)
    } else {
        (52, 211, 153)
    }
}

pub fn gauge_icons(kind: MetricKind, percent: u8) -> Vec<ksni::Icon> {
    ICON_SIZES
        .into_iter()
        .map(|size| render_icon(kind, percent.clamp(0, 100), size))
        .collect()
}

fn render_icon(kind: MetricKind, percent: u8, size: i32) -> ksni::Icon {
    let mut pixmap = Pixmap::new(size as u32, size as u32).expect("icon size is positive");
    let scale = size as f32 / DESIGN_SIZE;
    let transform = Transform::from_scale(scale, scale);
    let level = percent as f32 / 100.0;

    match kind {
        MetricKind::Cpu => draw_cpu(&mut pixmap, transform, level, percent),
        MetricKind::Memory => draw_memory(&mut pixmap, transform, level, percent),
        MetricKind::Disk => draw_disk(&mut pixmap, transform, level, percent),
    }

    encode_argb(&pixmap)
}

fn encode_argb(pixmap: &Pixmap) -> ksni::Icon {
    let source = pixmap.data();
    let mut data = vec![0u8; source.len()];
    for (pixel, target) in source.chunks_exact(4).zip(data.chunks_exact_mut(4)) {
        let alpha = pixel[3];
        target[0] = alpha;
        if alpha > 0 {
            // tiny-skia stores premultiplied RGBA; StatusNotifierItem expects
            // straight ARGB32 in network byte order.
            target[1] = unpremultiply(pixel[0], alpha);
            target[2] = unpremultiply(pixel[1], alpha);
            target[3] = unpremultiply(pixel[2], alpha);
        }
    }
    ksni::Icon {
        width: pixmap.width() as i32,
        height: pixmap.height() as i32,
        data,
    }
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    (u16::from(channel) * 255 / u16::from(alpha)).min(255) as u8
}

fn draw_cpu(pixmap: &mut Pixmap, transform: Transform, level: f32, percent: u8) {
    // Pins on all four sides.
    for offset in [22.0, 30.0, 38.0] {
        fill_rounded_rect(pixmap, transform, offset, 4.0, 4.0, 10.0, 1.6, BASELINE);
        fill_rounded_rect(pixmap, transform, offset, 50.0, 4.0, 10.0, 1.6, BASELINE);
        fill_rounded_rect(pixmap, transform, 4.0, offset, 10.0, 4.0, 1.6, BASELINE);
        fill_rounded_rect(pixmap, transform, 50.0, offset, 10.0, 4.0, 1.6, BASELINE);
    }
    // Chip body and the inner gauge window.
    fill_rounded_rect(pixmap, transform, 12.5, 12.5, 39.0, 39.0, 8.0, BASE);
    fill_rounded_rect(pixmap, transform, 20.5, 20.5, 23.0, 23.0, 4.5, WINDOW);
    if percent > 0 {
        let window = rounded_rect_path(20.5, 20.5, 23.0, 23.0, 4.5);
        let top = 20.5 + 23.0 * (1.0 - level);
        fill_clipped(
            pixmap,
            transform,
            window.as_ref(),
            20.5,
            top,
            23.0,
            43.5 - top,
            level_color(percent),
        );
    }
}

fn draw_memory(pixmap: &mut Pixmap, transform: Transform, level: f32, percent: u8) {
    // Module contact pins.
    for x in [8.0, 17.0, 26.0, 35.0, 44.0, 53.0] {
        fill_rounded_rect(pixmap, transform, x, 42.0, 4.0, 9.0, 1.3, BASELINE);
    }
    // Module body and gauge window.
    fill_rounded_rect(pixmap, transform, 4.5, 16.5, 55.0, 28.0, 5.5, BASE);
    fill_rounded_rect(pixmap, transform, 12.0, 22.5, 40.0, 16.0, 3.5, WINDOW);
    if percent > 0 {
        let window = rounded_rect_path(12.0, 22.5, 40.0, 16.0, 3.5);
        let top = 22.5 + 16.0 * (1.0 - level);
        fill_clipped(
            pixmap,
            transform,
            window.as_ref(),
            12.0,
            top,
            40.0,
            38.5 - top,
            level_color(percent),
        );
    }
}

fn draw_disk(pixmap: &mut Pixmap, transform: Transform, level: f32, percent: u8) {
    // Platter ring, gauge window and centre hub.
    fill_circle(pixmap, transform, 32.0, 32.0, 27.0, BASE);
    fill_circle(pixmap, transform, 32.0, 32.0, 19.5, WINDOW);
    if percent > 0 {
        let window = circle_path(32.0, 32.0, 19.5);
        // The circular window spans y = 12.5..51.5, so the fill rises from
        // its bottom edge to its top edge as the percentage goes 0 -> 100.
        let top = 12.5 + 39.0 * (1.0 - level);
        fill_clipped(
            pixmap,
            transform,
            window.as_ref(),
            12.5,
            top,
            39.0,
            51.5 - top,
            level_color(percent),
        );
    }
    fill_circle(pixmap, transform, 32.0, 32.0, 5.5, BASE);
}

fn paint(rgba: (u8, u8, u8, u8)) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color_rgba8(rgba.0, rgba.1, rgba.2, rgba.3);
    paint
}

fn fill_path(pixmap: &mut Pixmap, path: &Path, transform: Transform, rgba: (u8, u8, u8, u8)) {
    pixmap.fill_path(path, &paint(rgba), FillRule::Winding, transform, None);
}

#[allow(clippy::too_many_arguments)]
fn fill_rounded_rect(
    pixmap: &mut Pixmap,
    transform: Transform,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    rgba: (u8, u8, u8, u8),
) {
    if let Some(path) = rounded_rect_path(x, y, width, height, radius) {
        fill_path(pixmap, &path, transform, rgba);
    }
}

fn fill_circle(
    pixmap: &mut Pixmap,
    transform: Transform,
    cx: f32,
    cy: f32,
    radius: f32,
    rgba: (u8, u8, u8, u8),
) {
    if let Some(path) = circle_path(cx, cy, radius) {
        fill_path(pixmap, &path, transform, rgba);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_clipped(
    pixmap: &mut Pixmap,
    transform: Transform,
    clip: Option<&Path>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rgb: (u8, u8, u8),
) {
    let Some(clip) = clip else {
        return;
    };
    if height <= 0.0 || width <= 0.0 {
        return;
    }
    let Some(mut mask) = Mask::new(pixmap.width(), pixmap.height()) else {
        return;
    };
    mask.fill_path(clip, FillRule::Winding, true, transform);
    let Some(rect) = Rect::from_xywh(x, y, width, height) else {
        return;
    };
    pixmap.fill_rect(
        rect,
        &paint((rgb.0, rgb.1, rgb.2, 255)),
        transform,
        Some(&mask),
    );
}

fn rounded_rect_path(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let radius = radius.min(width / 2.0).min(height / 2.0).max(0.0);
    let mut builder = PathBuilder::new();
    builder.move_to(x + radius, y);
    builder.line_to(x + width - radius, y);
    builder.quad_to(x + width, y, x + width, y + radius);
    builder.line_to(x + width, y + height - radius);
    builder.quad_to(x + width, y + height, x + width - radius, y + height);
    builder.line_to(x + radius, y + height);
    builder.quad_to(x, y + height, x, y + height - radius);
    builder.line_to(x, y + radius);
    builder.quad_to(x, y, x + radius, y);
    builder.close();
    builder.finish()
}

fn circle_path(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    let k = 0.552_284_8 * radius;
    let mut builder = PathBuilder::new();
    builder.move_to(cx + radius, cy);
    builder.cubic_to(cx + radius, cy + k, cx + k, cy + radius, cx, cy + radius);
    builder.cubic_to(cx - k, cy + radius, cx - radius, cy + k, cx - radius, cy);
    builder.cubic_to(cx - radius, cy - k, cx - k, cy - radius, cx, cy - radius);
    builder.cubic_to(cx + k, cy - radius, cx + radius, cy - k, cx + radius, cy);
    builder.close();
    builder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_have_all_panel_sizes_and_argb_data() {
        for kind in [MetricKind::Cpu, MetricKind::Memory, MetricKind::Disk] {
            let icons = gauge_icons(kind, 42);
            assert_eq!(
                icons
                    .iter()
                    .map(|icon| (icon.width, icon.height))
                    .collect::<Vec<_>>(),
                ICON_SIZES
                    .into_iter()
                    .map(|size| (size, size))
                    .collect::<Vec<_>>()
            );
            for icon in icons {
                assert_eq!(icon.data.len(), (icon.width * icon.height * 4) as usize);
                // The outer corners stay transparent.
                assert_eq!(icon.data[0], 0);
                assert_eq!(*icon.data.last().unwrap(), 0);
            }
        }
    }

    #[test]
    fn thresholds_pick_green_amber_and_red() {
        assert_eq!(level_color(0), (52, 211, 153));
        assert_eq!(level_color(69), (52, 211, 153));
        assert_eq!(level_color(70), (255, 184, 48));
        assert_eq!(level_color(89), (255, 184, 48));
        assert_eq!(level_color(90), (255, 82, 70));
        assert_eq!(level_color(100), (255, 82, 70));
    }

    fn pixel_at(icon: &ksni::Icon, x: i32, y: i32) -> &[u8] {
        let offset = ((y * icon.width + x) * 4) as usize;
        &icon.data[offset..offset + 4]
    }

    fn centre_pixel(icon: &ksni::Icon) -> &[u8] {
        pixel_at(icon, icon.width / 2, icon.height / 2)
    }

    #[test]
    fn fill_grows_with_the_percentage() {
        let empty = &gauge_icons(MetricKind::Cpu, 0)[3];
        let full = &gauge_icons(MetricKind::Cpu, 60)[3];
        // 32 px icon, centre pixel: dark window when empty, green when full.
        let empty_pixel = centre_pixel(empty);
        let full_pixel = centre_pixel(full);
        assert!(empty_pixel[2] < 60, "pixel: {empty_pixel:?}");
        assert!(
            full_pixel[1] < 100 && full_pixel[2] > 180 && full_pixel[3] > 120,
            "pixel: {full_pixel:?}"
        );
    }

    #[test]
    fn high_load_turns_the_gauge_red() {
        let icon = &gauge_icons(MetricKind::Disk, 95)[3];
        let pixel = centre_pixel(icon);
        // The disk has a base-coloured hub at the very centre, so sample a
        // pixel below the hub inside the filled window.
        let x = 16;
        let y = 20;
        let offset = ((y * icon.width + x) * 4) as usize;
        let fill = &icon.data[offset..offset + 4];
        assert!(fill[1] > 220, "pixel: {fill:?}");
        assert!(fill[2] < 140, "pixel: {fill:?}");
        assert!(fill[3] < 140, "pixel: {fill:?}");
        // The hub itself stays in the pale base colour.
        assert!(pixel[1] > 150 && pixel[2] > 150);
    }

    #[test]
    fn disk_gauge_fills_the_whole_circular_window() {
        // 94 % must reach the top of the window, not stop near the centre.
        let high = &gauge_icons(MetricKind::Disk, 94)[3];
        let above_hub = pixel_at(high, 16, 9);
        assert!(
            above_hub[1] > 220 && above_hub[2] < 140 && above_hub[3] < 140,
            "pixel: {above_hub:?}"
        );

        // At half load the same spot above the hub is still the dark window.
        let half = &gauge_icons(MetricKind::Disk, 50)[3];
        let upper = pixel_at(half, 16, 9);
        assert!(upper[2] < 60, "pixel: {upper:?}");

        // A full disk fills the window right up to its top edge.
        let full = &gauge_icons(MetricKind::Disk, 100)[3];
        let top = pixel_at(full, 16, 7);
        assert!(
            top[1] > 220 && top[2] < 140 && top[3] < 140,
            "pixel: {top:?}"
        );
    }
}
