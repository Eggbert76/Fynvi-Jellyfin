use super::*;

// Reusable child surface for the playback header and in-app picture-in-picture.
// The mpv HWND is never recreated, so moving into the dock preserves playback.
#[derive(Default)]
pub(super) struct Pane {
    window: HWND,
    surface: Option<window::Surface>,
    layered: bool,
    rect: Box4,
}
impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            if !self.window.is_null() {
                DestroyWindow(self.window);
            }
        }
    }
}
impl Pane {
    pub(super) unsafe fn hide(&self) {
        if !self.window.is_null() {
            ShowWindow(self.window, SW_HIDE);
        }
    }
    unsafe fn draw(&mut self, parent: HWND, rect: Box4, alpha: u8, paint: impl FnOnce(&Brush)) {
        if alpha == 0 {
            self.hide();
            return;
        }
        let [x, y, a, b] = rect;
        let dc = GetDC(parent);
        let surface = self.surface.get_or_insert_with(|| window::Surface::new(dc));
        if !surface.reserve(dc, a, b) {
            ReleaseDC(parent, dc);
            return;
        }
        paint(&Brush(surface.dc));
        if self.window.is_null() {
            let name = w("FynviPlaybackPane");
            let inst = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                hInstance: inst,
                lpszClassName: name.as_ptr(),
                lpfnWndProc: Some(console::pane_proc),
                ..Default::default()
            });
            let create = |flags| {
                CreateWindowExW(
                    WS_EX_NOACTIVATE | flags,
                    name.as_ptr(),
                    null(),
                    WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS,
                    x,
                    y,
                    a,
                    b,
                    parent,
                    null_mut(),
                    inst,
                    null(),
                )
            };
            self.window = create(WS_EX_LAYERED);
            self.layered = !self.window.is_null();
            if self.window.is_null() {
                self.window = create(0);
            }
        }
        if !self.window.is_null() {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, surface.dc as isize);
            if self.rect != rect {
                let region = CreateRoundRectRgn(0, 0, a + 1, b + 1, 12, 12);
                if SetWindowRgn(self.window, region, 0) == 0 {
                    DeleteObject(region);
                }
                self.rect = rect;
            }
            if self.layered && SetLayeredWindowAttributes(self.window, 0, alpha, LWA_ALPHA) == 0 {
                self.layered = false;
                SetWindowLongW(self.window, GWL_EXSTYLE, WS_EX_NOACTIVATE as i32);
            }
            SetWindowPos(
                self.window,
                HWND_TOP,
                x,
                y,
                a,
                b,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let out = GetDC(self.window);
            BitBlt(out, 0, 0, a, b, surface.dc, 0, 0, SRCCOPY);
            ReleaseDC(self.window, out);
        }
        ReleaseDC(parent, dc);
    }
}
// A separate per-pixel-alpha child window: no solid background whatsoever.
#[derive(Default)]
pub(super) struct FloatingHeader {
    window: HWND,
    surface: Option<window::Surface>,
    key: Option<(i32, String, String, bool)>,
    alpha: u8,
    fallback: bool,
}
impl Drop for FloatingHeader {
    fn drop(&mut self) {
        unsafe {
            if !self.window.is_null() {
                DestroyWindow(self.window);
            }
        }
    }
}
impl FloatingHeader {
    pub(super) unsafe fn hide(&mut self) {
        if !self.window.is_null() {
            ShowWindow(self.window, SW_HIDE);
        }
        self.alpha = 0;
    }
    unsafe fn draw(&mut self, parent: HWND, a: i32, title: &str, sub: &str, hot: bool, alpha: u8) {
        let height = 76;
        let rect = [18, 16, a, height];
        let dc = GetDC(parent);
        let surface = self.surface.get_or_insert_with(|| window::Surface::new(dc));
        if !surface.reserve(dc, a, height) {
            ReleaseDC(parent, dc);
            return;
        }
        let changed = self
            .key
            .as_ref()
            .is_none_or(|(w, t, s, h)| *w != a || t != title || s != sub || *h != hot);
        if changed {
            paint_header(surface, a, title, sub, hot);
            self.key = Some((a, title.to_owned(), sub.to_owned(), hot));
        }
        if self.window.is_null() {
            let name = w("FynviFloatingHeader");
            let inst = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                hInstance: inst,
                lpszClassName: name.as_ptr(),
                lpfnWndProc: Some(console::pane_proc),
                ..Default::default()
            });
            self.window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE,
                name.as_ptr(),
                null(),
                WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS,
                rect[0],
                rect[1],
                a,
                height,
                parent,
                null_mut(),
                inst,
                null(),
            );
        }
        if !self.window.is_null() {
            // The header always stays above the video and pause plate, but never takes input.
            SetWindowPos(
                self.window,
                HWND_TOP,
                rect[0],
                rect[1],
                a,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if changed || self.alpha != alpha {
                if !self.fallback {
                    let size = SIZE { cx: a, cy: height };
                    let src = POINT { x: 0, y: 0 };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: alpha,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    if UpdateLayeredWindow(
                        self.window,
                        dc,
                        null(),
                        &size,
                        surface.dc,
                        &src,
                        0,
                        &blend,
                        ULW_ALPHA,
                    ) == 0
                    {
                        self.fallback = true;
                    }
                }
                if self.fallback {
                    // Color-key fallback preserves a transparent backdrop even on older systems.
                    SetWindowLongPtrW(self.window, GWLP_USERDATA, surface.dc as isize);
                    SetLayeredWindowAttributes(self.window, 0, alpha, LWA_COLORKEY | LWA_ALPHA);
                    let out = GetDC(self.window);
                    BitBlt(out, 0, 0, a, height, surface.dc, 0, 0, SRCCOPY);
                    ReleaseDC(self.window, out);
                }
                self.alpha = alpha;
            }
        }
        ReleaseDC(parent, dc);
    }
}
// Render the glyph and text into a monochrome mask, then add a soft, local
// shadow. The underlying video remains fully visible outside the lettering.
unsafe fn paint_header(
    surface: &mut window::Surface,
    width: i32,
    title: &str,
    sub: &str,
    hot: bool,
) {
    const H: i32 = 76;
    PatBlt(surface.dc, 0, 0, width, H, BLACKNESS);
    let d = Brush(surface.dc);
    d.glyph([6, 9, 46, 54], 0xe72b, if hot { 24 } else { 21 }, 0xffffff);
    if sub.is_empty() {
        d.label([67, 10, width - 82, 56], title, 24, 0xffffff, true, false);
    } else {
        d.label([67, 7, width - 82, 33], title, 23, 0xffffff, true, false);
        d.label([67, 39, width - 82, 28], sub, 16, 0xffffff, false, false);
    }
    GdiFlush();
    let w = width as usize;
    let h = H as usize;
    let mut mask = vec![0u32; w * h];
    for y in 0..h {
        for (x, &p) in surface.row(y as i32, width).iter().enumerate() {
            mask[y * w + x] = (((p >> 16) & 255) + ((p >> 8) & 255) + (p & 255)) / 3;
        }
    }
    // Separable 7-pixel blur. Recomputed only when the text or hovered arrow changes.
    let mut horizontal = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            horizontal[y * w + x] = (x.saturating_sub(3)..=(x + 3).min(w - 1))
                .map(|i| mask[y * w + i])
                .sum::<u32>()
                / 7;
        }
    }
    for y in 0..h {
        let row = surface.row(y as i32, width);
        for x in 0..w {
            let coverage = mask[y * w + x];
            let blur = (y.saturating_sub(3)..=(y + 3).min(h - 1))
                .map(|i| horizontal[i * w + x])
                .sum::<u32>()
                / 7;
            let shadow = (blur * 2).min(210);
            let alpha = coverage + (255 - coverage) * shadow / 255;
            let ink = if !sub.is_empty() && y >= 39 && x >= 67 {
                coverage * 235 / 255
            } else {
                coverage
            };
            let tint = if hot && x < 58 { accent() } else { 0xffffff };
            let r = ink * ((tint >> 16) & 255) / 255;
            let g = ink * ((tint >> 8) & 255) / 255;
            let b = ink * (tint & 255) / 255;
            row[x] = (alpha << 24) | (r << 16) | (g << 8) | b;
        }
    }
}
#[test]
fn header_transparency() {
    unsafe {
        let dc = GetDC(null_mut());
        let mut surface = window::Surface::new(dc);
        assert!(surface.reserve(dc, 690, 76));
        paint_header(
            &mut surface,
            690,
            "Meridian Signal",
            "S07 E13   An Echo in the Static",
            false,
        );
        assert_eq!(surface.row(0, 690)[0], 0);
        assert_eq!(surface.row(70, 690)[680], 0);
        let mut transparent = 0;
        let mut ink = 0;
        let mut shadow = 0;
        for y in 0..76 {
            for &p in surface.row(y, 690).iter() {
                let alpha = p >> 24;
                if alpha == 0 {
                    transparent += 1;
                }
                if alpha > 200 && (p & 0xffffff) > 0xaaaaaa {
                    ink += 1;
                }
                if alpha > 0 && (p & 0xffffff) == 0 {
                    shadow += 1;
                }
                assert!(
                    ((p >> 16) & 255) <= alpha && ((p >> 8) & 255) <= alpha && (p & 255) <= alpha
                );
            }
        }
        assert!(transparent > 690 * 76 * 3 / 4 && ink > 100 && shadow > 100);
        // Film-independent sample showing the transparent text over light/dark artwork.
        if std::env::var_os("LUMA_PREVIEW").is_some() {
            let mut preview = window::Surface::new(dc);
            assert!(preview.reserve(dc, 820, 180));
            let d = Brush(preview.dc);
            d.panel([0, 0, 820, 180], 0x0f2333, 0);
            d.panel([185, 0, 635, 180], 0xb8b4a9, 0);
            AlphaBlend(
                preview.dc,
                18,
                16,
                690,
                76,
                surface.dc,
                0,
                0,
                690,
                76,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                },
            );
            crate::check::dump(preview.dc, 820, 180, "floating-header");
        }
        ReleaseDC(null_mut(), dc);
    }
}
fn dock_geometry(a: i32, b: i32) -> Box4 {
    let width = (a * 32 / 100).clamp(300, 440).min(a - 32).max(1);
    let height = (width * 9 / 16 + 52).min(b - 100).max(53);
    [a - width - 18, b - height - 18, width, height]
}
impl Deck {
    pub unsafe fn enter_dock(&mut self) {
        if self.docked {
            return;
        }
        if self.controls.mini.is_some() {
            self.mini();
        }
        if self.full.is_some() {
            self.toggle();
        }
        self.docked = true;
        self.console.panel = None;
        self.controls.last_click = None;
        self.header.hide();
        for h in [self.console.glass, self.console.overlay, self.pause.layer] {
            if !h.is_null() {
                ShowWindow(h, SW_HIDE);
            }
        }
        window::frame_mode(GetParent(self.host), true);
        SetFocus(GetParent(self.host));
        self.video_size = (0, 0);
    }
    pub unsafe fn leave_dock(&mut self) {
        if !self.docked {
            return;
        }
        self.docked = false;
        self.dock_controls.hide();
        self.dock_rect = [0; 4];
        self.video_size = (0, 0);
        self.slide_phase = 1.;
        self.hidden = false;
        self.header_alpha = 255;
        self.motion();
        window::frame_mode(GetParent(self.host), false);
        SetFocus(GetParent(self.host));
    }
    pub fn dock_contains(&self, p: (i32, i32)) -> bool {
        self.docked && inside(self.dock_rect, p)
    }
    pub unsafe fn dock_click(&mut self, x: i32, y: i32) {
        let [l, t, a, b] = self.dock_rect;
        if y < t + b - 52 || x < l + a - 52 && x >= l + 52 {
            self.leave_dock();
        } else if x >= l + a - 52 {
            self.key(81);
        } else {
            self.key(32);
        }
    }
    pub unsafe fn draw_docked(&mut self, parent: HWND, a: i32, b: i32) {
        let r = dock_geometry(a, b);
        if self.dock_rect != r || self.video_size == (0, 0) {
            let [x, y, w, h] = r;
            SetWindowPos(
                self.host,
                HWND_TOP,
                x,
                y,
                w,
                h - 52,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            self.dock_rect = r;
            self.video_size = (w, h - 52);
        }
        let [x, y, w, h] = r;
        let title = self.series_title.clone();
        let paused = self.paused;
        self.dock_controls
            .draw(parent, [x, y + h - 52, w, 52], 255, |d| {
                d.panel([0, 0, w, 52], style::palette().2, 0);
                d.glyph([4, 2, 44, 48], if paused { 0xe768 } else { 0xe769 }, 19, FG);
                d.label([52, 3, w - 104, 22], &title, 14, FG, true, false);
                d.label(
                    [52, 25, w - 104, 22],
                    "Return to video",
                    13,
                    accent(),
                    true,
                    false,
                );
                d.glyph([w - 48, 2, 44, 48], 0xe711, 17, FG);
            });
    }
    #[cfg(test)]
    pub(crate) fn header_layer_state(&self) -> (bool, bool) {
        (!self.header.window.is_null(), self.header.fallback)
    }
    pub(super) unsafe fn draw_header(&mut self, parent: HWND, a: i32) {
        if self.header_alpha == 0 || self.controls.mini.is_some() {
            self.header.hide();
            return;
        }
        let wide = (a - 36).clamp(260, 690);
        let hot = inside([18, 16, 52, 58], self.pointer);
        self.header.draw(
            parent,
            wide,
            &self.series_title,
            &self.episode_title,
            hot,
            self.header_alpha,
        );
    }
}
#[test]
fn dock_layout() {
    for (a, b) in [(952, 598), (1440, 800), (3440, 1440)] {
        let [x, y, w, h] = dock_geometry(a, b);
        assert!(x >= 0 && y >= 78 && x + w <= a && y + h <= b);
        assert!(w >= 300 && h > 52);
    }
}
