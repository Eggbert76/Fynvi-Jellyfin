use super::*;
use std::{fs, path::PathBuf};
use windows_sys::Win32::Security::Cryptography::*;
fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")?;
    Some(hub::root().join("session.bin"))
}
pub(crate) fn protect(mut bytes: Vec<u8>, encrypt: bool) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as _,
            pbData: bytes.as_mut_ptr(),
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        let ok = if encrypt {
            CryptProtectData(&input, null(), null(), null(), null(), 1, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), 1, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let data = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(data)
    }
}

pub fn save_named(a: &Api, label: &str) -> Option<()> {
    let file = path()?;
    fs::create_dir_all(file.parent()?).ok()?;
    let data = json!([a.base, a.user, a.token, a.device, label]).to_string();
    fs::write(file, protect(data.into_bytes(), true)?).ok()
}

pub fn load_named() -> Option<(Api, String)> {
    let bytes = fs::read(path()?).ok()?;
    let mut fields: Vec<String> = serde_json::from_slice(&protect(bytes, false)?).ok()?;
    let label = if fields.len() == 5 {
        fields.pop()?
    } else {
        String::new()
    };
    let [base, user, token, device]: [String; 4] = fields.try_into().ok()?;
    Some((
        Api {
            base,
            user,
            token,
            device,
            ..Default::default()
        },
        label,
    ))
}
pub fn forget() {
    if let Some(p) = path() {
        let _ = fs::remove_file(p);
    }
}
#[test]
fn round_trip() {
    let x = b"sample session".to_vec();
    let enc = protect(x.clone(), true).unwrap();
    assert_ne!(enc, x);
    assert_eq!(protect(enc, false).unwrap(), x)
}
pub fn prefs() -> [bool; 5] {
    path()
        .and_then(|p| fs::read(p.with_file_name("display.json")).ok())
        .and_then(|b| serde_json::from_slice::<Vec<bool>>(&b).ok())
        .map(|saved| std::array::from_fn(|i| saved.get(i).copied().unwrap_or(true)))
        .unwrap_or([true; 5])
}
pub fn store(v: [bool; 5]) {
    if let Some(p) = path() {
        let _ = fs::write(p.with_file_name("display.json"), json!(v).to_string());
    }
}

fn archive(id: &str) -> Option<PathBuf> {
    if id.len() != 16 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(path()?.with_file_name(format!("profile-{id}.bin")))
}
pub fn park(api: &Api, label: &str) -> Option<()> {
    let p = archive(&hub::key(api))?;
    let data = json!([api.base, api.user, api.token, api.device, label]).to_string();
    fs::write(p, protect(data.into_bytes(), true)?).ok()
}
pub fn unpark(id: &str) -> Option<(Api, String)> {
    let bytes = fs::read(archive(id)?).ok()?;
    let [base, user, token, device, label]: [String; 5] =
        serde_json::from_slice(&protect(bytes, false)?).ok()?;
    let a = Api {
        base,
        user,
        token,
        device,
        ..Default::default()
    };
    (hub::key(&a) == id).then_some((a, label))
}
pub fn remove_profile(id: &str) {
    if let Some(p) = archive(id) {
        let _ = fs::remove_file(p);
    }
}
pub fn profiles() -> Vec<(String, Act)> {
    let mut out = vec![];
    if let Some(dir) = path().and_then(|p| fs::read_dir(p.parent()?).ok()) {
        for f in dir.flatten() {
            let n = f.file_name();
            let Some(id) = n
                .to_str()
                .and_then(|s| s.strip_prefix("profile-"))
                .and_then(|s| s.strip_suffix(".bin"))
            else {
                continue;
            };
            if let Some((api, label)) = unpark(id) {
                out.push((
                    format!("{label}   ·   {}", api.base),
                    Act::Profile(id.to_owned()),
                ));
            }
        }
    }
    out
}
