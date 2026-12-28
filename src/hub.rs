use super::*;
use std::{
    fs,
    hash::{Hash, Hasher},
    path::PathBuf,
    time::Instant,
};
// Existing Luma installations retain their profile in place. In particular,
// WebView2 cookies and DPAPI session bytes must remain under the same user.
fn select_root(base: &std::path::Path, exists: impl Fn(&std::path::Path) -> bool) -> PathBuf {
    let current = base.join("Fynvi");
    let previous = base.join("Luma");
    if exists(&current) || !exists(&previous) {
        current
    } else {
        previous
    }
}
pub fn root() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        select_root(
            &PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()),
            |p| p.is_dir(),
        )
    })
    .clone()
}
#[test]
fn rebrand_profile_root() {
    let base = std::path::Path::new("profiles");
    assert_eq!(select_root(base, |_| false), base.join("Fynvi"));
    assert_eq!(
        select_root(base, |p| p.ends_with("Luma")),
        base.join("Luma")
    );
    assert_eq!(select_root(base, |_| true), base.join("Fynvi"));
}
pub fn key(a: &Api) -> String {
    hash(&(a.base.as_str(), a.user.as_str()))
}
fn hash(v: impl Hash) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    format!("{:016x}", h.finish())
}
pub fn artwork(api: &Api, path: &str) -> Vec<u8> {
    if cfg!(test) {
        return api.raw(path, None).unwrap_or_default();
    }
    let dir = root().join("Artwork").join(key(api));
    let file = dir.join(hash(path));
    if let Ok(m) = fs::metadata(&file) {
        if m.len() < 24_000_000
            && m.modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|e| e.as_secs() < 604800)
        {
            if let Ok(bytes) = fs::read(&file) {
                return bytes;
            }
        }
    }
    let bytes = api.raw(path, None).unwrap_or_default();
    if !bytes.is_empty() {
        let _ = fs::create_dir_all(&dir);
        let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
        if fs::write(&tmp, &bytes).is_ok() {
            let _ = fs::rename(&tmp, &file);
        }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let mut files: Vec<_> = fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|f| {
                    let m = f.metadata().ok()?;
                    Some((m.modified().ok()?, m.len(), f.path()))
                })
                .collect();
            files.sort();
            let mut size = 0;
            for (_, n, p) in files.into_iter().rev() {
                size += n;
                if size > 256 * 1024 * 1024 {
                    let _ = fs::remove_file(p);
                }
            }
        });
    }
    bytes
}
pub struct Hub {
    pub ctx: context::Context,
    pub fx: style::Effects,
    pub config: Value,
    pub tab: usize,
    pub season: i64,
    pub offset: usize,
    pub data: Value,
    pub history: Vec<Value>,
    pub since: Instant,
    pub last_move: Instant,
    pub seerr: bool,
    pub pending: Option<(Value, Instant)>,
    pub editing: String,
    pub serial: u64,
    pub hidden: bool,
}
impl Default for Hub {
    fn default() -> Self {
        let mut config = fs::read(root().join("options.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        if !config["seerr"].is_string() {
            config["seerr"] = json!("");
        }
        style::apply(&config);
        Self {
            config,
            fx: Default::default(),
            ctx: Default::default(),
            tab: 0,
            season: -1,
            offset: 0,
            data: Value::Null,
            history: vec![],
            since: Instant::now(),
            last_move: Instant::now(),
            seerr: false,
            pending: None,
            editing: String::new(),
            serial: 0,
            hidden: false,
        }
    }
}
impl Hub {
    pub fn save(&self) {
        if !cfg!(test) {
            let _ = fs::create_dir_all(root());
            let _ = fs::write(root().join("options.json"), self.config.to_string());
        }
    }
    pub fn enabled(&self, k: &str) -> bool {
        self.config[k].as_bool().unwrap_or(true)
    }
    pub fn saved(&self, api: &Api) -> Vec<Value> {
        self.config["watchlist"][key(api)]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
}
pub unsafe fn menu(h: HWND, items: &[String]) -> usize {
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let m = CreatePopupMenu();
    for (i, label) in items.iter().enumerate() {
        AppendMenuW(m, MF_STRING, i + 1, w(&label.replace('&', "&&")).as_ptr());
    }
    let result = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, h, null());
    DestroyMenu(m);
    result as usize
}
pub fn detail(api: &Api, v: &Value) -> Value {
    let id = enc(txt(v, "Id"));
    let u = &api.user;
    let item = api
        .get(&format!("/Users/{u}/Items/{id}"))
        .or_else(|_| api.get(&format!("/Items/{id}?UserId={u}")))
        .ok()
        .filter(|d| d["Id"].is_string())
        .unwrap_or_else(|| v.clone());
    let mut result = json!({"item":item});
    if txt(v, "Type") == "Series" {
        result["episodes"] = json!(api.list(&format!(
            "/Shows/{id}/Episodes?UserId={u}&IsMissing=false&Fields=Overview,MediaStreams"
        )));
    }
    if txt(v, "Type") == "Person" {
        result["similar"]=json!(api.list(&format!("/Items?PersonIds={id}&Recursive=true&UserId={u}&IncludeItemTypes=Movie,Series&Fields=Overview,Genres&Limit=60")));
    } else {
        result["similar"] = json!(api.list(&format!(
            "/Items/{id}/Similar?UserId={u}&Fields=Overview,Genres,MediaStreams&Limit=24"
        )));
    }
    result
}
impl Ui {
    pub fn show_detail(&mut self, v: Value) {
        let Some(api) = self.api.clone() else { return };
        if let Some(old) = self.detail.replace(v.clone()) {
            if txt(&old, "Id") != txt(&v, "Id") {
                self.hub.history.push(old)
            }
        }
        self.hub.offset = 0;
        self.hub.season = -1;
        self.hub.tab = match txt(&v, "Type") {
            "Series" => 0,
            "Person" => 2,
            _ => 1,
        };
        self.hub.data = json!({"item":v});
        if !style::reduced() {
            self.hub.fx.transition = Some(Instant::now())
        }
        self.hub.serial += 1;
        let serial = self.hub.serial;
        let tx = self.tx.clone();
        if !api.base.is_empty() {
            thread::spawn(move || {
                let _ = tx.send(Msg::More(serial, detail(&api, &v)));
            });
        }
    }
    pub unsafe fn extra_panel(
        &mut self,
        d: &Brush,
        v: &Value,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) {
        let series = txt(v, "Type") == "Series";
        let person = txt(v, "Type") == "Person";
        let api = self.api.as_ref().unwrap();
        let saved = self.hub.saved(api).iter().any(|a| a["Id"] == v["Id"]);
        let mut left = x;
        for (i, label) in [
            "Episodes",
            "Cast",
            if person { "Filmography" } else { "Similar" },
        ]
        .iter()
        .enumerate()
        {
            if (i == 0 && !series) || (person && i != 2) {
                continue;
            }
            self.button(d, [left, y, 128, 36], label, Act::Tab(i), self.hub.tab == i);
            left += 136;
        }
        let fav = v["UserData"]["IsFavorite"] == true;
        if !person {
            self.button(
                d,
                [x + width - 286, y, 144, 36],
                if saved { "On watchlist" } else { "+ Watchlist" },
                Act::SaveTitle,
                saved,
            );
            self.button(
                d,
                [x + width - 134, y, 134, 36],
                if fav { "Favourited" } else { "Favourite" },
                Act::Favourite,
                fav,
            );
        }
        let mut items = match self.hub.tab {
            0 => self.hub.data["episodes"].as_array(),
            1 => v["People"].as_array(),
            _ => self.hub.data["similar"].as_array(),
        }
        .cloned()
        .unwrap_or_default();
        if self.hub.tab == 0 && !items.is_empty() {
            if self.hub.season < 0 {
                self.hub.season = items
                    .iter()
                    .map(|e| num(e, "ParentIndexNumber"))
                    .filter(|n| *n > 0)
                    .min()
                    .unwrap_or(0);
            }
            items.retain(|e| num(e, "ParentIndexNumber") == self.hub.season);
            self.button(
                d,
                [left, y, 145, 36],
                &format!("Season {}  ▾", self.hub.season),
                Act::Season,
                false,
            );
        }
        if items.is_empty() {
            d.label(
                [x, y + 49, width, 32],
                if self.hub.data["similar"].is_null() {
                    "Loading…"
                } else {
                    "Nothing available for this title"
                },
                16,
                DIM,
                false,
                false,
            );
            return;
        }
        let eps = self.hub.tab == 0;
        let cols = (width / if eps { 270 } else { 155 }).clamp(3, 12) as usize;
        let step = (width - 76) / cols as i32;
        let begin = self.hub.offset.min(items.len().saturating_sub(cols));
        let h = (height - 88).clamp(48, if eps { 185 } else { 230 });
        for (i, it) in items.iter_mut().skip(begin).take(cols).enumerate() {
            if self.hub.tab == 1 {
                it["Type"] = json!("Person");
            }
            let card = if eps {
                step - 14
            } else {
                (step - 14).min(h * 4 / 5).max(48)
            };
            let xx = x + 38 + i as i32 * step + (step - 14 - card) / 2;
            let portrait = self.hub.tab == 1;
            let r = [xx, y + 49, card, if portrait { card } else { h }];
            let hot = inside(
                [xx - (step - 14 - card) / 2, y + 49, step - 14, h + 33],
                self.mouse,
            );
            if portrait {
                let saved = SaveDC(d.0);
                let region = CreateEllipticRgn(xx, r[1], xx + card, r[1] + card);
                SelectClipRgn(d.0, region);
                self.poster(d, r, it, false, false);
                RestoreDC(d.0, saved);
                DeleteObject(region);
            } else {
                if hot {
                    d.panel([xx - 2, y + 47, card + 4, h + 4], accent(), 20)
                }
                self.poster(d, r, it, eps, false);
            }
            if eps {
                if hot
                    && self.prefs[4]
                    && !style::reduced()
                    && it["IsMissing"] != true
                    && !matches!(txt(it, "LocationType"), "Virtual" | "Remote")
                {
                    self.hub.fx.hovered = Some((it.clone(), self.hub.last_move, r));
                    if self.hub.fx.inline.matches(it) {
                        self.hub.fx.inline.paint(d.0, r);
                    }
                }
                let dur = num(it, "RunTimeTicks");
                let done = num(&it["UserData"], "PlaybackPositionTicks");
                if dur > 0 && (done > 0 || it["UserData"]["Played"] == true) {
                    let n = if it["UserData"]["Played"] == true {
                        card - 18
                    } else {
                        ((card - 18) as f64 * (done as f64 / dur as f64).min(1.)) as i32
                    };
                    d.panel([xx + 9, r[1] + h - 10, card - 18, 4], PANEL, 4);
                    d.panel([xx + 9, r[1] + h - 10, n, 4], accent(), 4);
                }
            }
            let tx = xx - (step - 14 - card) / 2;
            d.label(
                [tx, r[1] + r[3], step - 14, 30],
                &if eps {
                    title(it)
                } else {
                    txt(it, "Name").into()
                },
                16,
                if hot { accent() } else { FG },
                true,
                portrait,
            );
            if portrait && height > card + 102 {
                d.label(
                    [tx, r[1] + card + 27, step - 14, 22],
                    txt(it, "Role"),
                    13,
                    DIM,
                    false,
                    true,
                );
            }
            self.hits.push((
                [xx - (step - 14 - card) / 2, y + 49, step - 14, h + 32],
                Act::Info(it.clone()),
            ));
        }
        if begin > 0 {
            self.icon_button(
                d,
                [x, y + 49 + h / 2 - 15, 32, 32],
                0xe76b,
                Act::More(begin.saturating_sub(cols)),
            )
        }
        if begin + cols < items.len() {
            self.icon_button(
                d,
                [x + width - 34, y + 49 + h / 2 - 15, 32, 32],
                0xe76c,
                Act::More(begin + cols),
            )
        }
    }
}

impl Ui {
    pub unsafe fn edit_panel(&mut self, d: &Brush, width: i32, height: i32) {
        let x = (width - 600) / 2;
        let y = height / 2 - 100;
        let prompt = match self.hub.editing.as_str() {
            "discord" => "Discord application ID · clear to disable sharing",
            "updates" => "Trusted signed release folder · clear to disable",
            _ => "Seerr server URL",
        };
        d.label([x, y, 600, 44], prompt, 21, FG, true, false);
        d.panel([x, y + 60, 600, 50], PANEL, 18);
        for e in &self.edits[1..] {
            ShowWindow(*e, SW_HIDE);
        }
        MoveWindow(self.edits[0], x + 14, y + 72, 568, 24, 1);
        ShowWindow(self.edits[0], SW_SHOW);
        self.button(d, [x, y + 132, 134, 44], "Save", Act::EditDone(true), true);
        self.button(
            d,
            [x + 150, y + 132, 134, 44],
            "Cancel",
            Act::EditDone(false),
            false,
        );
        d.label([x, y + 182, 600, 45], &self.status, 16, FG, false, false);
    }
    pub unsafe fn hub_action(&mut self, act: Act) {
        let h = GetParent(self.edits[0]);
        let api = self.api.clone().unwrap();
        let tx = self.tx.clone();
        match act {
            Act::Tab(i) => {
                self.hub.tab = i;
                self.hub.offset = 0;
            }
            Act::More(i) => self.hub.offset = i,
            Act::Season => {
                let mut seasons: Vec<_> = self.hub.data["episodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| num(e, "ParentIndexNumber"))
                    .collect();
                seasons.sort();
                seasons.dedup();
                let pick = menu(
                    h,
                    &seasons
                        .iter()
                        .map(|s| format!("Season {s}"))
                        .collect::<Vec<_>>(),
                );
                if pick > 0 {
                    self.hub.season = seasons[pick - 1];
                    self.hub.offset = 0;
                }
            }
            Act::SaveTitle => {
                if let Some(v) = &self.detail {
                    let mut saved = self.hub.saved(&api);
                    let n = saved.len();
                    saved.retain(|a| a["Id"] != v["Id"]);
                    if saved.len() == n {
                        saved.insert(0, v.clone());
                    }
                    self.hub.fx.toast(if saved.len() > n {
                        "Added to watchlist"
                    } else {
                        "Removed from watchlist"
                    });
                    self.hub.config["watchlist"][key(&api)] = json!(saved);
                    self.hub.save();
                    if matches!(self.stack.last(), Some((Page::Home, _))) {
                        self.sections.retain(|r| r.0 != "Watchlist");
                        if !saved.is_empty() {
                            self.sections.push(("Watchlist".into(), saved));
                        }
                    }
                }
            }
            Act::Favourite => {
                if let Some(v) = &self.detail {
                    let id = txt(v, "Id").to_owned();
                    let save = v["UserData"]["IsFavorite"] != true;
                    let generation = self.gen;
                    thread::spawn(move || {
                        let result = api
                            .request(
                                &format!("/Users/{}/FavoriteItems/{}", api.user, enc(&id)),
                                if save { "POST" } else { "DELETE" },
                                None,
                            )
                            .map(|_| save);
                        let _ = tx.send(Msg::Fav(generation, id, result));
                    });
                }
            }
            Act::Explore => match menu(
                h,
                &[
                    "Surprise me".into(),
                    "Watchlist".into(),
                    "Search or request in Seerr".into(),
                    "Seerr requests".into(),
                    "Server activity / dashboard   F7".into(),
                    "Refresh library   F5".into(),
                ],
            ) {
                1 => {
                    let (generation, cancel) = self.begin_load();
                    let mut api = api;
                    api.cancel = Some(cancel);
                    self.status = "Choosing an unwatched film…".into();
                    thread::spawn(move || {
                        let v=api.list(&format!("/Items?UserId={}&Recursive=true&IsPlayed=false&IncludeItemTypes=Movie&Fields=Overview,Genres,MediaStreams&SortBy=Random&Limit=1",api.user)).into_iter().next();
                        let _ = tx.send(Msg::Surprise(generation, v));
                    });
                }
                2 => {
                    let saved = self.hub.saved(&api);
                    let n = menu(
                        h,
                        &if saved.is_empty() {
                            vec!["Add titles from their details page".into()]
                        } else {
                            saved.iter().map(|v| txt(v, "Name").into()).collect()
                        },
                    );
                    if n > 0 {
                        if let Some(v) = saved.get(n - 1) {
                            self.show_detail(v.clone())
                        }
                    }
                }
                5 => self.action(Act::ServerActivity),
                6 => self.action(Act::Reload),
                n @ (3 | 4) => {
                    if self.deck.is_some() {
                        self.hub.fx.toast("Close the mini-player first.");
                        return;
                    }
                    let query = read(self.edits[3]);
                    let path = if n == 4 {
                        "/requests".into()
                    } else if query.trim().is_empty() {
                        "/".into()
                    } else {
                        format!("/search?query={}", enc(query.trim()))
                    };
                    let base = txt(&self.hub.config, "seerr").trim_end_matches('/');
                    if parse(base).is_ok() {
                        let mut rc = RECT::default();
                        GetClientRect(h, &mut rc);
                        self.preview.clear();
                        self.spotlight = None;
                        self.hub.seerr = true;
                        self.web_home = web::Web::open(
                            h,
                            &format!("{base}{path}"),
                            [0, 46, rc.right, rc.bottom - 46],
                            true,
                        );
                        if self.web_home.is_none() {
                            self.status = "WebView2 unavailable".into()
                        }
                    } else {
                        self.status = "Set your Seerr address in More settings first.".into();
                    }
                }
                _ => {}
            },
            Act::Options => {
                let mut labels = vec![
                    "Accent colour".into(),
                    "Seerr address".into(),
                    "Discord activity sharing…".into(),
                    "Automatic update folder…".into(),
                ];
                let toggles = [
                    ("rotate", "Rotate previews"),
                    ("next", "Autoplay next episode"),
                    ("gpu", "GPU presentation"),
                    ("controller", "Controller input"),
                ];
                for (k, label) in toggles {
                    labels.push(format!(
                        "{label}     {}",
                        if self.hub.enabled(k) { "On" } else { "Off" }
                    ));
                }
                labels.push("Repair installation".into());
                labels.push("Check for updates".into());
                labels.push(format!(
                    "Windows system proxy: {}",
                    if self.hub.config["system_proxy"] == true {
                        "On"
                    } else {
                        "Off"
                    }
                ));
                labels.push("Export privacy-safe diagnostics".into());
                let n = menu(h, &labels);
                match n {
                    1 => {
                        let i = menu(
                            h,
                            &["Mint", "Lilac", "Ice", "Amber", "Rose"].map(String::from),
                        );
                        if i > 0 {
                            set_accent(i - 1);
                            self.hub.config["colour"] = json!(i - 1);
                        }
                    }
                    2..=4 => {
                        let k = ["seerr", "discord", "updates"][n - 2];
                        self.hub.editing = k.into();
                        SetWindowTextW(self.edits[0], w(txt(&self.hub.config, k)).as_ptr());
                        ShowWindow(self.edits[0], SW_SHOW);
                        SetFocus(self.edits[0]);
                        SendMessageW(self.edits[0], 0xb1, 0, -1);
                    }
                    5..=8 => {
                        let k = toggles[n - 5].0;
                        self.hub.config[k] = json!(!self.hub.enabled(k));
                    }
                    9 => runtime::setup(),
                    10 => update::check_public(),
                    11 => self.action(Act::ToggleProxy),
                    12 => match crate::diagnostics::export() {
                        Ok(path) => {
                            self.hub.fx.toast("Diagnostics exported");
                            let _ = windows::Win32::UI::Shell::ShellExecuteW(
                                None,
                                windows::core::w!("open"),
                                windows::core::PCWSTR(w(&path.to_string_lossy()).as_ptr()),
                                windows::core::PCWSTR::null(),
                                windows::core::PCWSTR::null(),
                                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
                            );
                        }
                        Err(_) => self.hub.fx.toast("Could not export diagnostics"),
                    },
                    _ => {}
                }
                self.hub.save();
            }
            Act::EditDone(ok) => {
                let k = self.hub.editing.clone();
                let value = read(self.edits[0]).trim().to_string();
                if ok {
                    if (k == "seerr" && !value.is_empty() && parse(&value).is_err())
                        || (k == "discord" && !value.is_empty() && value.parse::<u64>().is_err())
                        || (k == "updates"
                            && !value.is_empty()
                            && !PathBuf::from(&value).is_absolute())
                    {
                        self.status = "Please check this value".into();
                        return;
                    }
                    self.hub.config[k] = json!(value);
                    self.hub.save();
                }
                self.hub.editing.clear();
                SetWindowTextW(self.edits[0], w(&api.base).as_ptr());
                ShowWindow(self.edits[0], SW_HIDE);
                SetFocus(h);
            }
            _ => {}
        }
    }
}
