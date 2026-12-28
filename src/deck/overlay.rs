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
            let name = w("LumaPlaybackPane");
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
    pub(super) unsafe fn draw_header(&mut self, parent: HWND, a: i32) {
        if self.header_alpha == 0 || self.controls.mini.is_some() {
            self.header.hide();
            return;
        }
        let wide = (a - 36).clamp(260, 690);
        let title = self.series_title.clone();
        let sub = self.episode_title.clone();
        let hot = inside([18, 16, 52, 58], self.pointer);
        self.header
            .draw(parent, [18, 16, wide, 76], self.header_alpha, |d| {
                d.panel([0, 0, wide, 76], 0x101722, 12);
                d.panel([6, 9, 46, 54], if hot { 0x344451 } else { 0x202a36 }, 12);
                d.glyph([6, 9, 46, 54], 0xe72b, 21, FG);
                if sub.is_empty() {
                    d.label([67, 10, wide - 82, 56], &title, 24, FG, true, false);
                } else {
                    d.label([67, 7, wide - 82, 33], &title, 23, FG, true, false);
                    d.label([67, 39, wide - 82, 28], &sub, 16, 0xd8dce6, false, false);
                }
            });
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
