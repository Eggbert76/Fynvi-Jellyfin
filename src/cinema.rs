use super::*;
const GENRES: &[&str] = &[
    "",
    "Action",
    "Adventure",
    "Animation",
    "Comedy",
    "Crime",
    "Documentary",
    "Drama",
    "Family",
    "Fantasy",
    "Horror",
    "Mystery",
    "Romance",
    "Science Fiction",
    "Sci-Fi & Fantasy",
    "Thriller",
    "Western",
];
const SORT: &[&str] = &[
    "Title",
    "Newest release",
    "Latest added",
    "Highest rated",
    "Shortest first",
    "Random",
];
const LAYOUT: &[&str] = &["Posters", "Compact", "Large", "List"];
fn options(key: &str) -> Vec<String> {
    let labels: &[&str] = match key {
        "sort" => SORT,
        "view" => LAYOUT,
        "genre" => GENRES,
        "watched" => &["Any status", "Unwatched", "Watched"],
        "rating" => &["Any rating", "6+", "7+", "8+", "9+"],
        "quality" => &["Any quality", "4K", "1080p", "720p", "SD"],
        "letter" => {
            return std::iter::once("".into())
                .chain(('A'..='Z').map(|c| c.to_string()))
                .collect()
        }
        "year" => {
            let mut t = SYSTEMTIME::default();
            unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) }
            return std::iter::once("".into())
                .chain((1900..=t.wYear).rev().map(|y| y.to_string()))
                .collect();
        }
        _ => &[],
    };
    labels.iter().map(|v| v.to_string()).collect()
}
pub(crate) fn query(kind: &str, c: &Value) -> String {
    let (sort, dir) = match txt(c, "sort") {
        "Newest release" => ("PremiereDate", "Descending"),
        "Latest added" => ("DateCreated", "Descending"),
        "Highest rated" => ("CommunityRating", "Descending"),
        "Shortest first" => ("Runtime", "Ascending"),
        "Random" => ("Random", "Ascending"),
        _ => ("SortName", "Ascending"),
    };
    let mut q = format!("IncludeItemTypes={kind}&SortBy={sort}&SortOrder={dir}");
    for (key, param) in [
        ("genre", "Genres"),
        ("year", "Years"),
        ("letter", "NameStartsWith"),
    ] {
        let value = txt(c, key);
        if !value.is_empty() {
            q.push_str(&format!("&{param}={}", enc(value)))
        }
    }
    q.push_str(match txt(c, "watched") {
        "Watched" => "&IsPlayed=true",
        "Unwatched" => "&IsPlayed=false",
        _ => "",
    });
    q.push_str(match txt(c, "quality") {
        "4K" => "&MinWidth=3800",
        "1080p" => "&MinWidth=1900&MaxWidth=3799",
        "720p" => "&MinWidth=1280&MaxWidth=1899",
        "SD" => "&MaxWidth=1279",
        _ => "",
    });
    if matches!(txt(c, "rating"), "6+" | "7+" | "8+" | "9+") {
        q.push_str(&format!("&MinCommunityRating={}", &txt(c, "rating")[..1]))
    }
    q
}
impl Ui {
    pub(crate) fn resume_item(&self) -> Option<Value> {
        if self.detail.is_some()
            || !matches!(self.stack.last(), Some((Page::Home, _)))
            || !style::home_row("Continue watching", &self.hub.config).0
        {
            return None;
        }
        self.sections
            .iter()
            .find(|s| s.0 == "Continue watching")?
            .1
            .iter()
            .find(|v| {
                num(&v["UserData"], "PlaybackPositionTicks") > 0 && v["UserData"]["Played"] != true
            })
            .cloned()
    }
    pub(crate) unsafe fn explore(&mut self) {
        let mut list = vec![
            ("Surprise me   ›".into(), Act::Pick("surprise")),
            ("Watchlist".into(), Act::Option(2, String::new())),
            ("Profiles   ›".into(), Act::Pick("profiles")),
            (
                (if self.hub.config["cinema"] == true {
                    "Exit Cinema Mode"
                } else {
                    "Cinema Mode"
                })
                .to_owned()
                    + "    F8",
                Act::Pick("cinema"),
            ),
        ];
        for (i, name) in [
            "Search or request in Seerr",
            "Seerr requests",
            "Server activity    F7",
            "Refresh library    F5",
        ]
        .iter()
        .enumerate()
        {
            list.push((name.to_string(), Act::Option(i + 3, String::new())))
        }
        if let Some(v) = self.resume_item() {
            list.insert(
                0,
                (
                    format!(
                        "Resume {}    Ctrl+R",
                        if txt(&v, "SeriesName").is_empty() {
                            txt(&v, "Name")
                        } else {
                            txt(&v, "SeriesName")
                        }
                    ),
                    Act::Now(v),
                ),
            );
        }
        self.choices(list)
    }
    pub(crate) unsafe fn pick(&mut self, k: &'static str) {
        match k {
            "cinema" => {
                let on = self.hub.config["cinema"] != true;
                self.hub.config["cinema"] = json!(on);

                self.hub.save();
                self.hero_cache = None;
                self.scroll = 0;
                self.target = 0;
                self.hub.fx.toast(if on {
                    "Cinema Mode  ·  F8 to exit"
                } else {
                    "Desktop layout"
                });
            }
            "profiles" => self.profile_menu(),
            "surprise" => self.choices(
                GENRES
                    .iter()
                    .map(|s| {
                        (
                            (if s.is_empty() { "Any genre" } else { s }).to_string(),
                            Act::Option(1, s.to_string()),
                        )
                    })
                    .collect(),
            ),
            "clear" => self.set_filter(k, String::new()),
            _ => {
                let mut values = options(k);
                if k == "genre" {
                    for v in self.sections.iter().flat_map(|s| &s.1) {
                        for g in v["Genres"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                        {
                            if !values.iter().any(|s| s == g) {
                                values.push(g.to_owned())
                            }
                        }
                    }
                }
                self.choices(
                    values
                        .into_iter()
                        .map(|v| {
                            (
                                if v.is_empty() {
                                    format!("Any {k}")
                                } else {
                                    v.clone()
                                },
                                Act::Filter(k, v),
                            )
                        })
                        .collect(),
                )
            }
        }
    }
    pub(crate) unsafe fn set_filter(&mut self, k: &str, value: String) {
        let Some((Page::Browse(name, _, _), _)) = self.stack.last() else {
            return;
        };
        let name = name.clone();
        let c = &mut self.hub.config["library"][&name];
        if k == "clear" {
            *c = json!({})
        } else {
            c[k] = json!(value)
        }
        self.hub.save();
        self.scroll = 0;
        self.target = 0;
        if k != "view" {
            self.stack.pop();
            self.action(Act::Go(Page::Browse(name, String::new(), 0)))
        }
    }
    pub(crate) unsafe fn filters(&mut self, d: &Brush, x: i32, y: i32, width: i32, name: &str) {
        let c = self.hub.config["library"][name].clone();
        let fields = [
            ("sort", "Title"),
            ("genre", "Genre"),
            ("year", "Year"),
            ("rating", "Rating"),
            ("watched", "Status"),
            ("quality", "Quality"),
            ("letter", "A–Z"),
            ("view", "Posters"),
            ("clear", "Reset"),
        ];
        let step = ((width + 6) / fields.len() as i32).min(180);
        for (i, (k, default)) in fields.iter().enumerate() {
            let val = txt(&c, k);
            let label = if val.is_empty() { default } else { val };
            let r = [x + i as i32 * step, y, step - 6, 38];
            style::glass(d, r, style::SMALL_CORNER, inside(r, self.mouse));
            d.label(
                [r[0] + 8, y, r[2] - 16, 38],
                label,
                if step < 115 { 14 } else { 16 },
                if val.is_empty() || val == *default {
                    FG
                } else {
                    accent()
                },
                true,
                true,
            );
            self.hits.push((r, Act::Pick(k)));
        }
    }
}
#[test]
fn library_query() {
    let q = query(
        "Movie",
        &json!({"genre":"Sci-Fi & Fantasy","watched":"Unwatched","rating":"8+","quality":"4K","letter":"C","year":"2025"}),
    );
    for part in [
        "%26",
        "IsPlayed=false",
        "MinCommunityRating=8",
        "MinWidth=3800",
        "NameStartsWith=C",
        "Years=2025",
    ] {
        assert!(q.contains(part), "{q}");
    }
}

impl Ui {
    pub(crate) unsafe fn profile_menu(&mut self) {
        let mut entries = session::profiles();
        if self.api.is_some() {
            entries.push(("Add profile".into(), Act::Profile(String::new())));
        }
        if entries.is_empty() {
            self.status = "No other saved profiles. Sign in to add one.".into();
            return;
        }
        self.choices(entries)
    }
    pub(crate) unsafe fn switch_profile(&mut self, id: &str) {
        if self.deck.is_some() {
            self.hub.fx.toast("Close playback first");
            return;
        }
        let next = if id.is_empty() {
            None
        } else if let Some(p) = session::unpark(id) {
            Some(p)
        } else {
            self.status = "Could not open that profile.".into();
            return;
        };
        if let Some(a) = self.api.as_ref() {
            if session::park(
                a,
                if self.hub.profile_name.is_empty() {
                    &a.user[..a.user.len().min(8)]
                } else {
                    &self.hub.profile_name
                },
            )
            .is_none()
            {
                self.hub.fx.toast("Unable to save this profile");
                return;
            }
            self.reset_session(false);
        }
        self.hub.profile_name.clear();
        if let Some((mut api, label)) = next {
            api.proxy = self.hub.config["system_proxy"] == true;
            if session::save_named(&api, &label).is_none() {
                self.status = "Could not save the session.".into();
                return;
            }
            session::remove_profile(id);
            self.hub.profile_name = label;
            self.api = Some(api);
            self.action(Act::Go(Page::Home));
        }
    }
}
