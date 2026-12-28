use super::*;
use std::ffi::c_void;
use windows_sys::Win32::Networking::WinHttp::*;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn fail() -> String {
    format!("Connection failed ({})", std::io::Error::last_os_error())
}
fn handle(p: *mut c_void) -> Res<Handle> {
    if p.is_null() {
        Err(fail())
    } else {
        Ok(Handle(p))
    }
}
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
#[derive(Clone, Default)]
pub struct Api {
    pub base: String,
    pub user: String,
    pub token: String,
    pub device: String,
}
pub fn parse(s: &str) -> Res<(&str, u16, String, bool)> {
    let (ssl, rest) = if let Some(s) = s.strip_prefix("https://") {
        (true, s)
    } else {
        (
            false,
            s.strip_prefix("http://")
                .ok_or("Include http:// or https://")?,
        )
    };
    let (addr, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = if let Some((a, b)) = addr.split_once(':') {
        (a, b.parse::<u16>().map_err(|_| "Invalid port")?)
    } else {
        (addr, if ssl { 443 } else { 80 })
    };
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        || !path
            .bytes()
            .all(|b| b"/._-~%".contains(&b) || b.is_ascii_alphanumeric())
    {
        return Err("Enter your server root, without /web or query parameters".into());
    }
    Ok((
        host,
        port,
        if path.is_empty() {
            String::new()
        } else {
            format!("/{path}")
        },
        ssl,
    ))
}
impl Api {
    pub fn list(&self, path: &str) -> Vec<Value> {
        let Ok(v) = self.get(path) else { return vec![] };
        v["Items"]
            .as_array()
            .or_else(|| v.as_array())
            .cloned()
            .unwrap_or_default()
    }
    pub fn discover(&self, seed: Option<Value>) -> Vec<Section> {
        let mut rows = vec![];
        let u = &self.user;
        for (name,query) in [
        ("New episodes","IncludeItemTypes=Episode&IsPlayed=false&SortBy=DateCreated&SortOrder=Descending"),
        ("Recently added movies","IncludeItemTypes=Movie&SortBy=DateCreated&SortOrder=Descending"),
        ("Recently added series","IncludeItemTypes=Series&SortBy=DateCreated&SortOrder=Descending"),
        ("Rediscover favourites","IncludeItemTypes=Movie,Series&Filters=IsFavorite&SortBy=DatePlayed&SortOrder=Ascending")]{
            let items=self.list(&format!("/Items?UserId={u}&Recursive=true&Limit=24&Fields=Overview,Genres,MediaStreams,Studios,LocalTrailerCount&{query}"));
            if !items.is_empty(){rows.push((name.into(),items));}
        }
        let recent=seed.or_else(||self.list(&format!("/Items?UserId={u}&Recursive=true&IncludeItemTypes=Movie,Episode&IsPlayed=true&SortBy=DatePlayed&SortOrder=Descending&Limit=1")).into_iter().next());
        if let Some(v) = recent {
            let (id, name) = if txt(&v, "SeriesId").is_empty() {
                (txt(&v, "Id"), txt(&v, "Name"))
            } else {
                (txt(&v, "SeriesId"), txt(&v, "SeriesName"))
            };
            let items = self.list(&format!(
                "/Items/{}/Similar?UserId={u}&Limit=18&Fields=Overview,Genres,MediaStreams",
                enc(id)
            ));
            if !items.is_empty() {
                rows.insert(0, (format!("Because you watched {name}"), items));
            }
        }
        rows
    }
    pub fn auth(&self) -> String {
        format!(
            r#"MediaBrowser Client="Luma", Device="Windows", DeviceId="{}", Version="2.2.1", Token="{}""#,
            self.device, self.token
        )
    }
    pub fn raw(&self, path: &str, body: Option<Value>) -> Res<Vec<u8>> {
        self.request(path, if body.is_some() { "POST" } else { "GET" }, body)
    }
    pub fn request(&self, path: &str, verb: &str, body: Option<Value>) -> Res<Vec<u8>> {
        self.request_inner(path, verb, body, true)
    }
    pub fn public_get(path: &str) -> Res<Vec<u8>> {
        let api = Self {
            base: "https://api.github.com".into(),
            ..Default::default()
        };
        api.request_inner(path, "GET", None, false)
    }
    fn request_inner(
        &self,
        path: &str,
        verb: &str,
        body: Option<Value>,
        auth: bool,
    ) -> Res<Vec<u8>> {
        unsafe {
            let (host, port, prefix, ssl) = parse(&self.base)?;
            let s = handle(WinHttpOpen(
                w("Luma/0.1").as_ptr(),
                if auth {
                    WINHTTP_ACCESS_TYPE_NO_PROXY
                } else {
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
                },
                null(),
                null(),
                0,
            ))?;
            WinHttpSetTimeouts(s.0, 5000, 5000, 10000, 18000);
            let c = handle(WinHttpConnect(s.0, w(host).as_ptr(), port, 0))?;
            let r = handle(WinHttpOpenRequest(
                c.0,
                w(verb).as_ptr(),
                w(&(prefix.to_owned() + path)).as_ptr(),
                null(),
                null(),
                null(),
                if ssl { WINHTTP_FLAG_SECURE } else { 0 },
            ))?;
            let flag = WINHTTP_DISABLE_REDIRECTS;
            if WinHttpSetOption(
                r.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                &flag as *const _ as _,
                4,
            ) == 0
            {
                return Err(fail());
            }
            let data = body.map(|x| x.to_string()).unwrap_or_default();
            let n = data.len() as u32;
            let hdr = w(&if auth {
                format!(
                    "Authorization: {}\r\nContent-Type: application/json\r\n",
                    self.auth()
                )
            } else {
                "Accept: application/vnd.github+json\r\n".into()
            });
            if WinHttpSendRequest(
                r.0,
                hdr.as_ptr(),
                hdr.len() as u32 - 1,
                data.as_ptr() as _,
                n,
                n,
                0,
            ) == 0
                || WinHttpReceiveResponse(r.0, null_mut()) == 0
            {
                return Err(fail());
            }
            let mut code = 0u32;
            if WinHttpQueryHeaders(
                r.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                &mut code as *mut _ as _,
                &mut 4,
                null_mut(),
            ) == 0
            {
                return Err(fail());
            }
            if code == 401 {
                return Err("Sign-in rejected. Check your username and password.".into());
            }
            if !(200..300).contains(&code) {
                return Err(format!(
                    "Server returned HTTP {code}. Check your server address."
                ));
            }
            let mut buf = [0u8; 16384];
            let mut out = vec![];
            loop {
                let mut n = 0;
                if WinHttpReadData(r.0, buf.as_mut_ptr() as _, 16384, &mut n) == 0 {
                    return Err(fail());
                }
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n as usize]);
                if out.len() > 24_000_000 {
                    return Err("Response too large".into());
                }
            }
            Ok(out)
        }
    }
    pub fn get(&self, path: &str) -> Res<Value> {
        serde_json::from_slice(&self.raw(path, None)?)
            .map_err(|_| "Expected Jellyfin data. Check the server URL.".into())
    }
    pub fn login(base: String, name: String, password: String) -> Res<Api> {
        let mut api = Api {
            base: base
                .trim()
                .trim_end_matches('/')
                .trim_end_matches("/web")
                .to_owned(),
            device: format!(
                "luma-{:x}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ),
            ..Default::default()
        };
        let a: Value = serde_json::from_slice(&api.raw(
            "/Users/AuthenticateByName",
            Some(json!({"Username":name.trim(),"Pw":password})),
        )?)
        .map_err(|_| "Invalid Jellyfin response")?;
        api.user = txt(&a["User"], "Id").into();
        api.token = txt(&a, "AccessToken").into();
        if [&api.user, &api.token].iter().any(|s| {
            s.is_empty()
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        }) {
            return Err("Invalid session".into());
        }
        Ok(api)
    }
    pub fn page(&self, page: &Page) -> Res<Vec<Section>> {
        let u = &self.user;
        let list = |path: String| -> Res<Vec<Value>> {
            let v = self.get(&path)?;
            Ok(v["Items"]
                .as_array()
                .or_else(|| v.as_array())
                .cloned()
                .unwrap_or_default())
        };
        let mut sections = vec![];
        match page {
            Page::Home => {
                let latest=list(format!("/Items?UserId={u}&Recursive=true&IncludeItemTypes=Movie,Series&SortBy=DateCreated&SortOrder=Descending&Limit=24&Fields=Overview,Genres,ItemCounts,RemoteTrailers,Studios,MediaStreams,LocalTrailerCount"))?;
                for(label,path)in [("Continue watching",format!("/UserItems/Resume?UserId={u}&MediaTypes=Video&Limit=18&Fields=Overview,Genres,ItemCounts,RemoteTrailers,Studios,MediaStreams,LocalTrailerCount")),("Next up",format!("/Shows/NextUp?UserId={u}&Limit=18&Fields=Overview,Genres,ItemCounts,RemoteTrailers,Studios,MediaStreams,LocalTrailerCount"))]{
if let Ok(items)=list(path){if !items.is_empty(){sections.push((label.into(),items))}}}
                sections.push(("Recently added".into(), latest));
                clean_home(&mut sections);
            }
            Page::Browse(title, filter, start) => {
                let v=self.get(&format!("/Items?UserId={u}&Recursive=true&Fields=Overview,Genres,ItemCounts,RemoteTrailers,Studios,MediaStreams,LocalTrailerCount&Limit=60&StartIndex={start}&{filter}"))?;
                let items = v["Items"].as_array().cloned().unwrap_or_default();
                let total = v["TotalRecordCount"].as_u64().unwrap_or(0);
                sections.push((format!("{title}    /    {total}"), items))
            }
            Page::Series(id, title) => {
                let eps = list(format!(
                    "/Shows/{}/Episodes?UserId={u}&Fields=Overview,Genres,ItemCounts,RemoteTrailers,Studios,MediaStreams,LocalTrailerCount",
                    enc(id)
                ))?;
                for e in eps {
                    let label = format!("{title}    /    Season {}", num(&e, "ParentIndexNumber"));
                    if sections.last().is_none_or(|s| s.0 != label) {
                        sections.push((label, vec![]))
                    }
                    sections.last_mut().unwrap().1.push(e)
                }
            }
        }
        Ok(sections)
    }
}
#[test]
fn paths() {
    assert_eq!(
        parse("https://example.org/jellyfin").unwrap(),
        ("example.org", 443, "/jellyfin".into(), true)
    );
    assert!(parse("http://foo@bar").is_err());
    assert_eq!(enc("A & B"), "A%20%26%20B")
}

fn clean_home(rows: &mut Vec<Section>) {
    let mut seen = std::collections::HashSet::new();
    for (name, items) in rows.iter_mut() {
        if name == "Next up" || name == "Continue watching" {
            items.retain(|v| seen.insert(txt(v, "Id").to_owned()));
        }
    }
    rows.retain(|s| !s.1.is_empty());
}
#[test]
fn separate_rows() {
    let a = json!({"Id":"1"});
    let b = json!({"Id":"2"});
    let mut rows = vec![
        ("Continue watching".into(), vec![a.clone()]),
        ("Next up".into(), vec![a, b.clone()]),
    ];
    clean_home(&mut rows);
    assert_eq!(rows[1].1, vec![b]);
}
