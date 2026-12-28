use super::*;
use windows_sys::Win32::System::{
    SystemInformation::GetSystemTimeAsFileTime,
    Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
};

pub(crate) fn finishes(remaining: i64) -> Option<String> {
    if remaining <= 0 {
        return None;
    }
    unsafe {
        let mut now = FILETIME::default();
        GetSystemTimeAsFileTime(&mut now);
        let ticks = ((now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64)
            .checked_add(remaining as u64)?;
        let then = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        let mut utc = SYSTEMTIME::default();
        let mut local = SYSTEMTIME::default();
        if FileTimeToSystemTime(&then, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(null(), &utc, &mut local) == 0
        {
            return None;
        }
        Some(format!("{:02}:{:02}", local.wHour, local.wMinute))
    }
}

impl Deck {
    pub(super) unsafe fn button(&self, d: &Brush, r: Box4, key: usize, hot: bool, active: bool) {
        let mut g = null_mut();
        if gp::GdipCreateFromHDC(d.0, &mut g) != 0 {
            return;
        }
        gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias8x8);
        gp::GdipTranslateWorldTransform(
            g,
            (r[0] + r[2] / 2) as f32,
            (r[1] + r[3] / 2) as f32,
            gp::MatrixOrderAppend,
        );
        let ink = if r[3] == 38 && active {
            BG
        } else if hot || active {
            accent()
        } else {
            0xffffff
        };
        let mut brush = null_mut();
        let mut pen = null_mut();
        gp::GdipCreateSolidFill(0xffffffff, &mut brush);
        gp::GdipCreatePen1(0xff000000 | ink, 2., gp::UnitPixel, &mut pen);
        gp::GdipSetPenLineCap197819(pen, gp::LineCapRound, gp::LineCapRound, 0);
        gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
        let disc = |radius: f32, c| {
            gp::GdipSetSolidFillColor(brush, c);
            gp::GdipFillEllipse(g, brush as _, -radius, -radius, 2. * radius, 2. * radius);
        };
        let line = |coords: &[(i32, i32)], width: f32| {
            let mut points = [gp::PointF { X: 0., Y: 0. }; 10];
            for (p, &(x, y)) in points.iter_mut().zip(coords) {
                p.X = x as f32;
                p.Y = y as f32;
            }
            gp::GdipSetPenWidth(pen, width);
            gp::GdipDrawLines(g, pen, points.as_ptr(), coords.len() as i32);
        };
        let arc = |x: f32, y: f32, r: f32, start: f32, sweep: f32| {
            gp::GdipDrawArc(g, pen, x - r, y - r, r * 2., r * 2., start, sweep);
        };
        if key == 32 {
            let radius = if hot { 26. } else { 24. };
            disc(radius + 2., 0x38000000);
            disc(
                radius,
                if hot {
                    0xff000000 | accent()
                } else {
                    0xfff6f8ff
                },
            );
            gp::GdipSetPenColor(pen, 0xff0b101b);
            if self.paused {
                let pts = [
                    gp::PointF { X: -5.5, Y: -9. },
                    gp::PointF { X: 9.5, Y: 0. },
                    gp::PointF { X: -5.5, Y: 9. },
                ];
                gp::GdipSetSolidFillColor(brush, 0xff0b101b);
                gp::GdipFillPolygon2(g, brush as _, pts.as_ptr(), 3);
                gp::GdipSetPenWidth(pen, 4.);
                gp::GdipDrawPolygon(g, pen, pts.as_ptr(), 3);
            } else {
                for x in [-5, 5] {
                    line(&[(x, -8), (x, 8)], 5.6);
                }
            }
        } else {
            if (hot || active) && r[3] != 38 {
                disc(
                    if r[2] < 40 { 17. } else { 20. },
                    if hot {
                        0x26ffffff
                    } else {
                        0x16000000 | accent()
                    },
                );
            }
            match key {
                37 | 39 => {
                    let dir = if key == 37 { -1 } else { 1 };
                    gp::GdipSetPenWidth(pen, 2.3);
                    arc(0., 1., 13., -90., -dir as f32 * 307.);
                    line(&[(dir * 4, -12), (0, -16), (dir * 4, -12), (0, -8)], 2.3);
                }
                81 => {
                    line(&[(9, 0), (-9, 0)], 2.4);
                    line(&[(-1, -8), (-9, 0), (-1, 8)], 2.4);
                }
                70 => {
                    for x in [-1, 1] {
                        for y in [-1, 1] {
                            if self.full.is_some() {
                                line(&[(x * 10, y * 4), (x * 4, y * 4), (x * 4, y * 10)], 2.3);
                            } else {
                                line(&[(x * 9, y * 3), (x * 9, y * 9), (x * 3, y * 9)], 2.3);
                            }
                        }
                    }
                }
                80 | SUB => {
                    line(&[(-10, -7), (10, -7), (10, 7), (-10, 7), (-10, -7)], 2.);
                    if key == 80 {
                        for y in [-1, 1, 3] {
                            line(&[(0, y), (6, y)], 2.);
                        }
                    } else {
                        line(&[(-6, 0), (-4, 0)], 1.8);
                        line(&[(0, 0), (6, 0)], 1.8);
                        line(&[(-6, 3), (1, 3)], 1.8);
                        line(&[(5, 3), (6, 3)], 1.8);
                    }
                }
                73 => line(
                    &[
                        (-10, 1),
                        (-6, 1),
                        (-3, -8),
                        (2, 8),
                        (5, -2),
                        (7, 1),
                        (10, 1),
                    ],
                    2.2,
                ),
                AUDIO => {
                    for (i, b) in [3, 7, 10, 5, 2].into_iter().enumerate() {
                        let x = i as i32 * 4 - 8;
                        line(&[(x, -b), (x, b)], 2.5);
                    }
                }
                77 => {
                    line(
                        &[
                            (-10, -3),
                            (-6, -3),
                            (-1, -8),
                            (-1, 8),
                            (-6, 3),
                            (-10, 3),
                            (-10, -3),
                        ],
                        2.,
                    );
                    if active {
                        line(&[(4, -3), (10, 3)], 2.);
                        line(&[(4, 3), (10, -3)], 2.);
                    } else {
                        arc(-2., 0., 7., -33., 66.);
                        if self.console.level >= 50 {
                            arc(-2., 0., 11.5, -40., 80.);
                        }
                    }
                }
                _ => {}
            }
        }
        gp::GdipDeleteBrush(brush as _);
        gp::GdipDeletePen(pen);
        gp::GdipDeleteGraphics(g);
        if matches!(key, 37 | 39) {
            d.label([r[0], r[1] + 2, r[2], r[3]], "10", 13, ink, true, true);
        }
    }
}
