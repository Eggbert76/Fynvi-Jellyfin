//! Bounded, per-profile snapshots. All I/O runs on existing loader threads.
use super::*;
use std::{fs, path::PathBuf, time::Duration};
const MAX: u64 = 8 * 1024 * 1024;
struct Slot {
    path: PathBuf,
    tag: String,
}
fn slot(api: &Api, page: &Page) -> Option<Slot> {
    let (name, filter) = match page {
        Page::Home => ("Home", ""),
        Page::Browse(n, q, 0) if matches!(n.as_str(), "Movies" | "Series" | "Favourites") => {
            (n.as_str(), q.as_str())
        }
        _ => return None,
    };
    let key = hub::key(api);
    Some(Slot {
        path: hub::root().join("Library-v4").join(&key).join(name),
        tag: hub::hash((&key, name, filter)),
    })
}
fn fresh(path: &std::path::Path, seconds: u64) -> bool {
    fs::metadata(path).is_ok_and(|m| {
        m.len() <= MAX
            && m.modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|a| a < Duration::from_secs(seconds))
    })
}
fn decode(tag: &str, bytes: Vec<u8>) -> Option<Vec<Section>> {
    let (key, rows): (String, Vec<Section>) =
        serde_json::from_slice(&session::protect(bytes, false)?).ok()?;
    (key == tag && rows.iter().any(|s| !s.1.is_empty())).then_some(rows)
}
pub fn read(api: &Api, page: &Page) -> Option<Vec<Section>> {
    if cfg!(test) || api.cancelled() || api.is_expired() {
        return None;
    }
    let s = slot(api, page)?;
    if !fresh(&s.path, 86400) {
        return None;
    }
    decode(&s.tag, fs::read(s.path).ok()?)
}
pub fn write(api: &Api, page: &Page, rows: &[Section]) {
    if cfg!(test) || api.cancelled() || api.is_expired() {
        return;
    }
    let Some(s) = slot(api, page) else { return };
    let Ok(data) = serde_json::to_vec(&(s.tag, rows)) else {
        return;
    };
    if data.len() as u64 > MAX {
        return;
    }
    let Some(bytes) = session::protect(data, true) else {
        return;
    };
    if fs::create_dir_all(s.path.parent().unwrap()).is_err() {
        return;
    }
    let tmp = s.path.with_extension(format!(
        "{}-{:?}.tmp",
        std::process::id(),
        thread::current().id()
    ));
    if fs::write(&tmp, bytes).is_err()
        || api.cancelled()
        || api.is_expired()
        || fs::rename(&tmp, s.path).is_err()
    {
        let _ = fs::remove_file(tmp);
    }
}
pub fn preload(api: &Api, library: &Value) {
    if cfg!(test) {
        return;
    }
    for (name, kind) in [("Movies", "Movie"), ("Series", "Series")] {
        if api.cancelled() || api.is_expired() {
            break;
        }
        let page = Page::Browse(name.into(), cinema::query(kind, &library[name]), 0);
        if slot(api, &page).is_some_and(|s| fresh(&s.path, 900)) {
            continue;
        }
        if let Ok(rows) = api.page(&page) {
            write(api, &page, &rows)
        }
    }
}
#[test]
fn isolated_snapshots() {
    let mut a = Api::default();
    let page = Page::Browse("Movies".into(), "a".into(), 0);
    let s = slot(&a, &page).unwrap();
    let data =
        serde_json::to_vec(&(&s.tag, vec![("Films", vec![json!({"Name":"Example"})])])).unwrap();
    let bytes = session::protect(data, true).unwrap();
    assert_eq!(
        decode(&s.tag, bytes.clone()).unwrap()[0].1[0]["Name"],
        "Example"
    );
    a.user = "different".into();
    assert!(decode(&slot(&a, &page).unwrap().tag, bytes.clone()).is_none());
    assert!(decode(
        &slot(
            &Api::default(),
            &Page::Browse("Movies".into(), "b".into(), 0)
        )
        .unwrap()
        .tag,
        bytes
    )
    .is_none());
    assert!(slot(&a, &Page::Browse("Search".into(), "".into(), 0)).is_none());
    assert!(decode(&s.tag, vec![1, 2]).is_none());
}
