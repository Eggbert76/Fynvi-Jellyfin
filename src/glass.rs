use super::*;
use std::cell::RefCell;
use style::{mix, opaque, palette};

#[derive(Default)]
struct Cache {
    small: Option<window::Surface>,
    source: Vec<u32>,
}
thread_local! {static CACHE: RefCell<Cache> = RefCell::new(Cache::default());}

// Separable five-tap binomial filter on the reduced backdrop. Clamp the
// samples at the control boundary to avoid bleeding neighbouring labels.
fn filter(src: &[u32], stride: usize, center: usize, len: usize) -> u32 {
    let mut rb = 0;
    let mut g = 0;
    for (i, weight) in [1, 4, 6, 4, 1].into_iter().enumerate() {
        let c = src[(center + i).saturating_sub(2).min(len - 1) * stride];
        rb += (c & 0xff00ff) * weight;
        g += (c & 0xff00) * weight;
    }
    ((rb >> 4) & 0xff00ff) | ((g >> 4) & 0xff00)
}

unsafe fn blur(d: &Brush, [x, y, w, h]: Box4, corner: i32) -> bool {
    if d.0.is_null()
        || opaque()
        || RESIZING.get()
        || w < 16
        || h < 16
        || w > 1000
        || h > 860
        || x < 0
        || y < 0
    {
        return false;
    }
    CACHE.with(|slot| {
        let Ok(mut cache) = slot.try_borrow_mut() else {
            return false;
        };
        let Cache { small, source } = &mut *cache;
        let surface = small.get_or_insert_with(|| window::Surface::new(d.0));
        let (sw, sh) = ((w / 6).max(4), (h / 6).max(4));
        if !surface.reserve(d.0, sw, sh) {
            return false;
        }
        SetStretchBltMode(surface.dc, HALFTONE);
        SetBrushOrgEx(surface.dc, 0, 0, null_mut());
        if StretchBlt(surface.dc, 0, 0, sw, sh, d.0, x, y, w, h, SRCCOPY) == 0 {
            return false;
        }
        GdiFlush();
        let (a, b) = (sw as usize, sh as usize);
        source.resize(a * b, 0);
        for j in 0..b {
            let row = surface.row(j as i32, sw);
            for i in 0..a {
                source[j * a + i] = filter(row, 1, i, a);
            }
        }
        for j in 0..b {
            for (i, p) in surface.row(j as i32, sw).iter_mut().enumerate() {
                *p = filter(&source[i..], a, j, b);
            }
        }
        let saved = SaveDC(d.0);
        if saved == 0 {
            return false;
        }
        let clip = CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, corner, corner);
        let mut ok = false;
        if !clip.is_null() {
            if ExtSelectClipRgn(d.0, clip, RGN_AND) != 0 {
                SetStretchBltMode(d.0, HALFTONE);
                SetBrushOrgEx(d.0, 0, 0, null_mut());
                ok = StretchBlt(d.0, x, y, w, h, surface.dc, 0, 0, sw, sh, SRCCOPY) != 0;
            }
            DeleteObject(clip);
        }
        RestoreDC(d.0, saved);
        ok
    })
}

pub(crate) unsafe fn gradient(d: &Brush, r: Box4, c: i32, from: u32, to: u32) {
    if d.0.is_null() {
        native::submit(fynvi_core::scene::Command::Glass {
            rect: r,
            radius: c as f32 / 2.,
            from,
            to,
        });
        return;
    }
    let [x, y, w, h] = r;
    let mut g = null_mut();
    let mut brush = null_mut();
    let mut path = null_mut();
    if gp::GdipCreateFromHDC(d.0, &mut g) != 0 {
        d.soft_panel(r, from, c);
        return;
    }
    gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias8x8);
    gp::GdipSetPixelOffsetMode(g, gp::PixelOffsetModeHalf);
    let start = gp::Point { X: x, Y: y };
    let end = gp::Point { X: x, Y: y + h };
    if gp::GdipCreateLineBrushI(&start, &end, from, to, gp::WrapModeTileFlipXY, &mut brush) == 0 {
        if w == h && c >= w {
            gp::GdipFillEllipseI(g, brush as _, x, y, w, h);
        } else if gp::GdipCreatePath(gp::FillModeWinding, &mut path) == 0 {
            let c = c.clamp(1, w.min(h));
            for (px, py, angle) in [
                (x, y, 180.),
                (x + w - c, y, 270.),
                (x + w - c, y + h - c, 0.),
                (x, y + h - c, 90.),
            ] {
                gp::GdipAddPathArc(path, px as f32, py as f32, c as f32, c as f32, angle, 90.);
            }
            gp::GdipClosePathFigure(path);
            gp::GdipFillPath(g, brush as _, path);
            gp::GdipDeletePath(path);
        }
        gp::GdipDeleteBrush(brush as _);
    }
    gp::GdipDeleteGraphics(g);
}
unsafe fn material(d: &Brush, r: Box4, corner: i32, hot: bool, backdrop: bool) {
    let [x, y, w, h] = r;
    if w < 5 || h < 5 {
        return;
    }
    let c = corner.clamp(4, w.min(h));
    let base = mix(palette().1, palette().2, if hot { 90 } else { 60 });
    let tone = mix(base, accent(), if hot { 10 } else { 2 });
    let inner = [x + 1, y + 1, w - 2, h - 2];
    if opaque() {
        d.soft_panel(r, 0xff000000 | mix(tone, FG, 18), c);
        d.soft_panel(inner, 0xff000000 | tone, c - 2);
        return;
    }
    let sampled = backdrop && blur(d, r, c);
    let deep = h > 120;
    // Directional highlight and darker lower edge. Preserve underlying colour.
    gradient(
        d,
        r,
        c,
        if hot { 0x70ffffff } else { 0x45ffffff },
        0x15ffffff,
    );
    let opacity = if deep {
        218
    } else if sampled {
        150
    } else {
        177
    };
    gradient(
        d,
        inner,
        c - 2,
        (opacity << 24) | mix(tone, FG, if hot { 13 } else { 5 }),
        ((opacity + 20) << 24) | tone,
    );
}
pub unsafe fn glass(d: &Brush, r: Box4, c: i32, hot: bool) {
    material(d, r, c, hot, false)
}
pub unsafe fn frost(d: &Brush, r: Box4, c: i32) {
    material(d, r, c, false, true)
}

#[test]
fn native_glass_respects_transparency_preference() {
    for opaque in [true, false] {
        style::apply(&json!({"opaque":opaque}));
        let scene = native::record(180, 80, || unsafe {
            frost(&Brush::native(), [5, 5, 140, 42], 42);
        });
        assert_eq!(scene.commands.len(), 2);
        for command in scene.commands {
            match command {
                fynvi_core::scene::Command::Fill { argb, .. } => {
                    assert!(opaque && argb >> 24 == 255)
                }
                fynvi_core::scene::Command::Glass { from, to, .. } => {
                    assert!(!opaque && from != to)
                }
                _ => panic!("Unexpected material command"),
            }
        }
    }
}
#[test]
fn blur_keeps_flat_colour_and_softens_edges() {
    let a = [0xff9933; 5];
    for i in 0..5 {
        assert_eq!(filter(&a, 1, i, 5), a[i]);
    }
    let a = [0, 0, 0xffffff, 0, 0];
    assert_eq!(filter(&a, 1, 2, 5), 0x5f5f5f);
    assert_eq!(filter(&a, 1, 1, 5), filter(&a, 1, 3, 5));
    assert!(filter(&a, 1, 1, 5) > filter(&a, 1, 0, 5));
}
