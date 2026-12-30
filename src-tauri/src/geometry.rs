use crate::domain::{Axis, Placement, Profile};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}
#[cfg(any(windows, test))]
impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.w as i32
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h as i32
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub work: Rect,
    pub bounds: Rect,
    pub scale: f64,
    pub primary: bool,
}
impl Screen {
    pub fn px(&self, dp: f64) -> u32 {
        (dp * self.scale).round().max(1.0) as u32
    }
}

pub fn screen_for<'a>(screens: &'a [Screen], id: &str) -> Option<&'a Screen> {
    screens
        .iter()
        .find(|s| s.id == id)
        .or_else(|| screens.iter().find(|s| s.primary))
        .or_else(|| screens.first())
}
#[cfg(any(windows, test))]
pub fn screen_at(screens: &[Screen], x: i32, y: i32) -> Option<&Screen> {
    screens
        .iter()
        .find(|s| s.bounds.contains(x, y))
        .or_else(|| {
            screens.iter().min_by_key(|s| {
                let r = s.bounds;
                let dx = i64::from(x) - i64::from(x.clamp(r.x, r.right() - 1));
                let dy = i64::from(y) - i64::from(y.clamp(r.y, r.bottom() - 1));
                dx * dx + dy * dy
            })
        })
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Layout {
    pub cols: usize,
    pub max_cells: usize,
    pub width: u32,
    pub height: u32,
}

pub fn layout(s: &Screen, p: &Profile, count: usize, has_mic: bool) -> Layout {
    let zoom = f64::from(p.size) / 100.0;
    let width = match p.style {
        0 => 240.0,
        2 => 112.0,
        _ => 282.0,
    };
    let width = if has_mic { width + 26.0 } else { width };
    let cell = s.px(width * zoom).min(s.work.w);
    let line_height = if p.style == 1 { 56.0 } else { 40.0 };
    let line = s.px(line_height * zoom).min(s.work.h);
    let max_cols = (s.work.w / cell).max(1) as usize;
    let max_rows = (s.work.h / line).max(1) as usize;
    let count = count.max(1).min(max_cols * max_rows);
    let cols = if p.horizontal {
        count.min(max_cols)
    } else {
        count.div_ceil(max_rows).min(max_cols)
    };
    Layout {
        cols,
        max_cells: max_cols * max_rows,
        width: cell * cols as u32,
        height: line * count.div_ceil(cols) as u32,
    }
}

fn place_axis(start: i32, span: u32, size: u32, scale: f64, axis: &Axis) -> i32 {
    let free = span.saturating_sub(size);
    let gap = |dp| (f64::from(dp) * scale).round() as u32;
    let offset = match axis {
        Axis::Near(dp) => gap(*dp).min(free),
        Axis::Far(dp) => free.saturating_sub(gap(*dp)),
        Axis::Free(ratio) => (ratio * f64::from(free)).round() as u32,
    };
    start + offset as i32
}

pub fn positioned(s: &Screen, p: &Placement, l: Layout) -> Rect {
    Rect {
        x: place_axis(s.work.x, s.work.w, l.width, s.scale, &p.x),
        y: place_axis(s.work.y, s.work.h, l.height, s.scale, &p.y),
        w: l.width,
        h: l.height,
    }
}
#[cfg(any(windows, test))]
fn magnet(s: i32, span: u32, len: u32, start: i32, snap: u32) -> Axis {
    let free = span.saturating_sub(len);
    let offset = (start - i32::min(start, s)).min(free as i32) as u32;
    if offset.min(free - offset) <= snap {
        if offset <= free - offset {
            Axis::Near(0)
        } else {
            Axis::Far(0)
        }
    } else {
        Axis::Free(f64::from(offset) / f64::from(free))
    }
}
#[cfg(any(windows, test))]
pub fn dragged(s: &Screen, layout: Layout, x: i32, y: i32, grab: (f64, f64)) -> Placement {
    let x = x - (grab.0 * s.scale).round() as i32;
    let y = y - (grab.1 * s.scale).round() as i32;
    Placement {
        monitor: s.id.clone(),
        x: magnet(s.work.x, s.work.w, layout.width, x, s.px(8.0)),
        y: magnet(s.work.y, s.work.h, layout.height, y, s.px(8.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(scale: f64) -> Screen {
        Screen {
            id: "left".into(),
            name: "Pantalla".into(),
            work: Rect {
                x: -1600,
                y: 40,
                w: 1600,
                h: 860,
            },
            bounds: Rect {
                x: -1600,
                y: 0,
                w: 1600,
                h: 900,
            },
            scale,
            primary: true,
        }
    }
    #[test]
    fn eight_snaps_nine_does_not() {
        let s = screen(1.0);
        let l = layout(&s, &Profile::default(), 1, false);
        for (x, snapped) in [
            (-1592, true),
            (-1591, false),
            (-(l.width as i32) + 8, false),
        ] {
            assert_eq!(
                matches!(dragged(&s, l, x, 100, (0.0, 0.0)).x, Axis::Near(0)),
                snapped
            );
        }
        assert_eq!(
            dragged(&s, l, -(l.width as i32) - 8, 100, (0.0, 0.0)).x,
            Axis::Far(0)
        );
        assert!(matches!(
            dragged(&s, l, -(l.width as i32) - 9, 100, (0.0, 0.0)).x,
            Axis::Free(_)
        ));
    }
    #[test]
    fn corners_grow_inward_across_dpi_and_counts() {
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            let s = screen(dpi);
            for horizontal in [false, true] {
                let p = Profile {
                    horizontal,
                    size: 150,
                    style: 1,
                    ..Profile::default()
                };
                for n in [1, 4, 15] {
                    for x in [Axis::Near(0), Axis::Far(0)] {
                        for y in [Axis::Near(0), Axis::Far(0)] {
                            let r = positioned(
                                &s,
                                &Placement {
                                    monitor: s.id.clone(),
                                    x: x.clone(),
                                    y: y.clone(),
                                },
                                layout(&s, &p, n, true),
                            );
                            assert_eq!(
                                if matches!(x, Axis::Near(_)) {
                                    r.x
                                } else {
                                    r.right()
                                },
                                if matches!(x, Axis::Near(_)) {
                                    s.work.x
                                } else {
                                    s.work.right()
                                }
                            );
                            assert_eq!(
                                if matches!(y, Axis::Near(_)) {
                                    r.y
                                } else {
                                    r.bottom()
                                },
                                if matches!(y, Axis::Near(_)) {
                                    s.work.y
                                } else {
                                    s.work.bottom()
                                }
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn widget_styles_reserve_names_percentages_and_detail_rows() {
        let screen = screen(1.0);
        let mut profile = Profile::default();
        profile.style = 0;
        let compact = layout(&screen, &profile, 1, true);
        profile.style = 1;
        let detailed = layout(&screen, &profile, 1, true);
        profile.style = 2;
        let minimal = layout(&screen, &profile, 1, true);
        assert!(detailed.width > compact.width && compact.width > minimal.width);
        assert!(detailed.height > compact.height && compact.height == minimal.height);
    }

    #[test]
    fn removed_monitor_falls_back_and_returns() {
        let left = screen(1.25);
        let right = Screen {
            id: "right".into(),
            work: Rect {
                x: 0,
                y: 0,
                w: 800,
                h: 1200,
            },
            bounds: Rect {
                x: 0,
                y: 0,
                w: 800,
                h: 1200,
            },
            ..screen(1.0)
        };
        assert_eq!(
            screen_for(std::slice::from_ref(&right), "left").unwrap().id,
            "right"
        );
        let screens = [right, left];
        assert_eq!(screen_for(&screens, "left").unwrap().id, "left");
        assert_eq!(screen_at(&screens, -1, 100).unwrap().id, "left");
        assert_eq!(screen_at(&screens, 0, 100).unwrap().id, "right");
    }
}
