use super::*;
use std::collections::VecDeque;
const RESUME: &str = "Continue watching";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Resume,
    Start,
    All,
    Clear,
    Played(bool),
    Fav(bool),
    Info,
    Web,
}
impl Command {
    fn label(self) -> (&'static str, u32) {
        match self {
            Self::Resume => ("Resume", 0xe768),
            Self::Start => ("Play from beginning", 0xe72c),
            Self::All => ("Play all from here", 0xe8fd),
            Self::Clear => ("Remove from Continue Watching", 0xed1a),
            Self::Played(true) => ("Mark as watched", 0xe73e),
            Self::Played(false) => ("Mark as unwatched", 0xe7b3),
            Self::Fav(true) => ("Add to favourites", 0xeb51),
            Self::Fav(false) => ("Remove from favourites", 0xeb52),
            Self::Info => ("Details", 0xe946),
            Self::Web => ("More in Jellyfin Web", 0xe774),
        }
    }
    fn success(self) -> &'static str {
        match self {
            Self::Played(true) => "Marked as watched",
            Self::Played(false) => "Marked as unwatched",
            Self::Fav(true) => "Added to favourites",
            Self::Fav(false) => "Removed from favourites",
            _ => "Removed from Continue Watching",
        }
    }
}
pub struct Popup {
    item: Value,
    anchor: (i32, i32),
    commands: Vec<Command>,
    selected: Option<usize>,
    rows: Vec<Box4>,
}
#[derive(Default)]
pub struct Context {
    pub popup: Option<Popup>,
    pub queue: VecDeque<Value>,
    pub pending: Option<String>,
}
impl Api {
    fn change_item(&self, id: &str, cmd: Command) -> Res<()> {
        let k = enc(id);
        let u = enc(&self.user);
        let response = match cmd {
            Command::Clear => self.raw(
                &format!("/UserItems/{k}/UserData?UserId={u}"),
                Some(json!({"PlaybackPositionTicks":0})),
            )?,
            Command::Played(on) => self.request(
                &format!("/UserPlayedItems/{k}?UserId={u}"),
                if on { "POST" } else { "DELETE" },
                None,
            )?,
            Command::Fav(on) => self.request(
                &format!("/UserFavoriteItems/{k}?UserId={u}"),
                if on { "POST" } else { "DELETE" },
                None,
            )?,
            _ => return Err("Unknown action".into()),
        };
        if cmd == Command::Clear && !response.is_empty() {
            let data: Value =
                serde_json::from_slice(&response).map_err(|_| "Unexpected reply from Jellyfin")?;
            if data["PlaybackPositionTicks"]
                .as_i64()
                .is_some_and(|t| t != 0)
            {
                return Err("Jellyfin kept the resume point".into());
            }
        }
        Ok(())
    }
}
impl Ui {
    pub fn popup_at(&mut self, pt: (i32, i32)) {
        if self.busy || self.api.is_none() || self.deck.is_some() {
            return;
        }
        let v = self.hits.iter().rev().find_map(|(r, act)| {
            if !inside(*r, pt) {
                return None;
            }
            match act {
                Act::Open(v) | Act::Info(v) | Act::Now(v) | Act::Menu(v) => Some(v.clone()),
                _ => None,
            }
        });
        if let Some(v) = v {
            self.open_popup(v, pt);
        }
    }
    pub fn open_popup(&mut self, v: Value, anchor: (i32, i32)) {
        use Command::*;
        let id = txt(&v, "Id");
        if id.is_empty() {
            return;
        }
        let mut commands = vec![];
        let row = self.sections.iter().find(|s| s.0 == RESUME).and_then(|s| {
            s.1.iter()
                .position(|it| it["Id"] == v["Id"])
                .map(|i| (i, s.1.len()))
        });
        if matches!(
            txt(&v, "Type"),
            "Episode" | "Movie" | "Video" | "MusicVideo"
        ) || row.is_some()
        {
            if num(&v["UserData"], "PlaybackPositionTicks") > 0 {
                commands.push(Resume);
            }
            commands.push(Start);
            if let Some((idx, count)) = row {
                if idx + 1 < count {
                    commands.push(All);
                }
                commands.push(Clear);
            }
            commands.push(Played(v["UserData"]["Played"] != true));
        }
        commands.extend([Fav(v["UserData"]["IsFavorite"] != true), Info, Web]);
        self.target = self.scroll;
        self.hub.ctx.popup = Some(Popup {
            item: v,
            anchor,
            commands,
            selected: None,
            rows: vec![],
        });
    }
    pub unsafe fn popup_draw(&mut self, d: &Brush, w: i32, h: i32) {
        let Some(m) = self.hub.ctx.popup.as_mut() else {
            return;
        };
        let a = 344;
        let b = 66 + 42 * m.commands.len() as i32;
        let x = m.anchor.0.clamp(10, (w - a - 12).max(10));
        let y = m.anchor.1.clamp(79, (h - b - 12).max(79));
        d.wash([0, 0, w, h], 0x8102060c, 0x9202060c, true);
        d.panel(
            [x - 1, y - 1, a + 2, b + 2],
            style::mix(style::palette().2, FG, 23),
            26,
        );
        style::frost(d, [x, y, a, b], style::GLASS_CORNER);
        d.label(
            [x + 20, y + 6, a - 40, 40],
            &title(&m.item),
            16,
            FG,
            true,
            false,
        );
        d.panel([x + 16, y + 49, a - 32, 1], 0x414853, 0);
        m.rows.clear();
        for (i, c) in m.commands.iter().enumerate() {
            let r = [x + 7, y + 56 + i as i32 * 42, a - 14, 40];
            m.rows.push(r);
            let hot = m.selected == Some(i);
            if hot {
                d.panel(r, style::mix(style::palette().2, accent(), 16), 14);
            }
            let (label, icon) = c.label();
            d.glyph(
                [x + 13, r[1], 38, 40],
                icon,
                17,
                if hot { accent() } else { DIM },
            );
            d.label(
                [x + 58, r[1], a - 65, 40],
                label,
                16,
                if hot { accent() } else { FG },
                hot,
                false,
            );
        }
    }
    pub unsafe fn popup_input(&mut self, message: u32, key: usize, pt: (i32, i32)) -> bool {
        let Some(m) = self.hub.ctx.popup.as_mut() else {
            return false;
        };
        let old = m.selected;
        match message {
            WM_MOUSEMOVE | WM_LBUTTONUP => {
                m.selected = m.rows.iter().position(|r| inside(*r, pt));
                if message == WM_MOUSEMOVE {
                    return old != m.selected;
                }
            }
            WM_KEYDOWN if matches!(key, 38 | 40) => {
                let n = m.commands.len();
                m.selected = Some(if key == 38 {
                    (old.unwrap_or(0) + n - 1) % n
                } else {
                    old.map_or(0, |i| (i + 1) % n)
                });
                return true;
            }
            WM_KEYDOWN if key == 13 => {}
            _ => {
                self.hub.ctx.popup = None;
                return true;
            }
        }
        let m = self.hub.ctx.popup.take().unwrap();
        if let Some(cmd) = m.selected.map(|i| m.commands[i]) {
            self.run_item(m.item, cmd);
        }
        true
    }
    unsafe fn run_item(&mut self, item: Value, cmd: Command) {
        use Command::*;
        let Some(api) = self.api.clone() else { return };
        let id = txt(&item, "Id").to_owned();
        match cmd {
            Resume => self.action(Act::Now(item)),
            Start => {
                self.detail = Some(item);
                self.action(Act::Play(0));
            }
            All => {
                if let Some(row) = self.sections.iter().find(|s| s.0 == RESUME) {
                    self.hub.ctx.queue = row
                        .1
                        .iter()
                        .skip_while(|v| v["Id"] != item["Id"])
                        .skip(1)
                        .cloned()
                        .collect();
                    self.action(Act::Now(item));
                }
            }
            Info => self.action(Act::Info(item)),
            Web => {
                let h = GetParent(self.edits[0]);
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                self.hub.seerr = false;
                self.web_home = web::Web::open(
                    h,
                    &format!(
                        "{}#/details?id={}{}",
                        web::home_url(&api.base),
                        enc(&id),
                        item["ServerId"]
                            .as_str()
                            .map(|id| format!("&serverId={}", enc(id)))
                            .unwrap_or_default()
                    ),
                    [0, 46, r.right, r.bottom - 46],
                    false,
                );
                if self.web_home.is_none() {
                    self.hub.fx.toast("Jellyfin Web unavailable");
                }
            }
            _ => {
                if self.hub.ctx.pending.is_some() {
                    self.hub.fx.toast("Waiting for Jellyfin");
                    return;
                }
                self.hub.ctx.pending = Some(id.clone());
                let tx = self.tx.clone();
                let user = hub::key(&api);
                thread::spawn(move || {
                    let result = api.change_item(&id, cmd);
                    let _ = tx.send(Msg::Changed(user, id, cmd, result));
                });
            }
        }
    }
    pub fn changed(&mut self, user: String, id: String, cmd: Command, result: Res<()>) {
        self.hub.ctx.pending = None;
        if self.api.as_ref().map(hub::key) != Some(user) {
            return;
        }
        if let Err(e) = result {
            self.status = e;
            self.hub.fx.toast("Jellyfin could not save the change");
            return;
        }
        let clear = matches!(cmd, Command::Clear | Command::Played(_));
        let update = |it: &mut Value| {
            if txt(it, "Id") != id {
                return;
            }
            if clear {
                it["UserData"]["PlaybackPositionTicks"] = json!(0);
                it["UserData"]["PlayedPercentage"] = Value::Null;
            }
            match cmd {
                Command::Played(done) => it["UserData"]["Played"] = json!(done),
                Command::Fav(on) => it["UserData"]["IsFavorite"] = json!(on),
                _ => {}
            }
        };
        for (name, items) in &mut self.sections {
            if clear && name == RESUME {
                items.retain(|v| txt(v, "Id") != id);
            }
            for it in items {
                update(it)
            }
        }
        self.sections.retain(|s| s.0 != RESUME || !s.1.is_empty());
        if let Some(it) = self.detail.as_mut() {
            update(it);
        }
        if let Some(episodes) = self.hub.data["episodes"].as_array_mut() {
            for it in episodes {
                update(it)
            }
        }
        self.hub.fx.toast(cmd.success());
    }
}
#[test]
fn resume_update_only_writes_position() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api {
        base: format!("http://{}", server.local_addr().unwrap()),
        user: "me".into(),
        ..Default::default()
    };
    let task = thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        let mut r = BufReader::new(&socket);
        let mut header = String::new();
        while !header.ends_with("\r\n\r\n") {
            assert!(r.read_line(&mut header).unwrap() > 0);
        }
        assert!(header.starts_with("POST /UserItems/ep/UserData?UserId=me "));
        let n = header
            .lines()
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .and_then(|s| s.trim().parse::<usize>().ok())
            })
            .unwrap();
        let mut b = vec![0; n];
        r.read_exact(&mut b).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&b).unwrap(),
            json!({"PlaybackPositionTicks":0})
        );
        let reply = json!({"PlaybackPositionTicks":0,"Played":true,"PlayCount":2}).to_string();
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            reply.len(),
            reply
        )
        .unwrap();
    });
    api.change_item("ep", Command::Clear).unwrap();
    task.join().unwrap();
}
