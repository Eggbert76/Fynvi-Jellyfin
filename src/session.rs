use super::*;
use std::{fs, path::PathBuf};
use windows_sys::Win32::Security::Cryptography::*;
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Luma")
            .join("session.bin"),
    )
}
fn protect(mut bytes: Vec<u8>, encrypt: bool) -> Option<Vec<u8>> {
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
pub fn save(a: &Api) -> Option<()> {
    let file = path()?;
    fs::create_dir_all(file.parent()?).ok()?;
    let data = json!([a.base, a.user, a.token, a.device]).to_string();
    fs::write(file, protect(data.into_bytes(), true)?).ok()
}
pub fn load() -> Option<Api> {
    let bytes = fs::read(path()?).ok()?;
    let [base, user, token, device]: [String; 4] =
        serde_json::from_slice(&protect(bytes, false)?).ok()?;
    Some(Api {
        base,
        user,
        token,
        device,
        ..Default::default()
    })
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
