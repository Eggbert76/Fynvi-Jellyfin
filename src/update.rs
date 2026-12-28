use std::{fs, io::Write, path::Path};
use windows::{core::PCWSTR, Win32::Security::Cryptography::*};
const RELEASE_API: &str = "/repos/Eggbert76/Luma-Jellyfin/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/Eggbert76/Luma-Jellyfin/releases/latest";
const REBRAND_API: &str = "/repos/Eggbert76/Fynvi-Jellyfin/releases/latest";
const REBRAND_PAGE: &str = "https://github.com/Eggbert76/Fynvi-Jellyfin/releases/latest";
static CHECKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn check_public() {
    use std::sync::atomic::Ordering;
    if CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let (result, page) = match crate::server::Api::public_get(REBRAND_API) {
            Ok(bytes) => (
                release_status(&bytes, env!("CARGO_PKG_VERSION")),
                REBRAND_PAGE,
            ),
            Err(_) => (
                crate::server::Api::public_get(RELEASE_API)
                    .and_then(|bytes| release_status(&bytes, env!("CARGO_PKG_VERSION"))),
                RELEASE_PAGE,
            ),
        };
        let (message, flags) = match result {
            Ok((tag, true)) => (
                format!("Fynvi {tag} is available. Open the official release page?"),
                MB_YESNO | MB_ICONINFORMATION,
            ),
            Ok(_) => (
                format!("Fynvi {} is up to date.", env!("CARGO_PKG_VERSION")),
                MB_OK | MB_ICONINFORMATION,
            ),
            Err(e) => (
                format!("Could not check GitHub for updates.\n{e}"),
                MB_OK | MB_ICONWARNING,
            ),
        };
        if MessageBoxW(
            std::ptr::null_mut(),
            crate::w(&message).as_ptr(),
            crate::w("Fynvi · Updates").as_ptr(),
            flags,
        ) == IDYES
        {
            // Fixed official repository URL, never a URL supplied by a response.
            let _ = windows::Win32::UI::Shell::ShellExecuteW(
                None,
                windows::core::w!("open"),
                PCWSTR(crate::w(page).as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
        }
        CHECKING.store(false, Ordering::Release);
    });
}
fn release_status(bytes: &[u8], installed: &str) -> Result<(String, bool), String> {
    let release: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "Invalid release response")?;
    let tag = release["tag_name"]
        .as_str()
        .ok_or("Missing release version")?;
    let parsed = version(tag.strip_prefix('v').unwrap_or(tag)).ok_or("Invalid release version")?;
    let current = version(installed).ok_or("Invalid installed version")?;
    Ok((tag.to_owned(), parsed > current))
}
#[test]
fn public_release_status() {
    for (tag, newer) in [
        ("v2.2.1", true),
        ("v2.2.0", false),
        ("v2.1.99", false),
        ("v2.10.0", true),
    ] {
        let bytes = serde_json::to_vec(&serde_json::json!({"tag_name":tag})).unwrap();
        assert_eq!(
            release_status(&bytes, "2.2.0").unwrap(),
            (tag.to_string(), newer)
        );
    }
    for bad in ["{}", "not json", r#"{"tag_name":"v2.3.0-beta"}"#] {
        assert!(release_status(bad.as_bytes(), "2.2.0").is_err());
    }
    assert_eq!(
        RELEASE_API,
        "/repos/Eggbert76/Luma-Jellyfin/releases/latest"
    );
}
fn version(s: &str) -> Option<[u32; 3]> {
    let p: Vec<_> = s
        .split('.')
        .map(str::parse::<u32>)
        .collect::<Result<_, _>>()
        .ok()?;
    p.try_into().ok()
}
fn valid(v: &str, exe: &[u8], sig: &[u8]) -> bool {
    if sig.len() != 384 || exe.len() > 64 * 1024 * 1024 || !exe.starts_with(b"MZ") {
        return false;
    }
    // Keep the existing signing domain so prior publisher tooling stays compatible.
    let mut data = format!("Luma/{v}/").into_bytes();
    data.extend_from_slice(exe);
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        let mut key = BCRYPT_KEY_HANDLE::default();
        let mut hash = [0u8; 32];
        if BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            Default::default(),
        )
        .is_err()
        {
            return false;
        }
        let ok = BCryptHash(alg, None, &data, &mut hash).is_ok();
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        if !ok
            || BCryptOpenAlgorithmProvider(
                &mut alg,
                BCRYPT_RSA_ALGORITHM,
                PCWSTR::null(),
                Default::default(),
            )
            .is_err()
        {
            return false;
        }
        let imported = BCryptImportKeyPair(
            alg,
            None,
            BCRYPT_RSAPUBLIC_BLOB,
            &mut key,
            include_bytes!("publisher.bin"),
            0,
        )
        .is_ok();
        let mut verified = false;
        if imported {
            let info = BCRYPT_PKCS1_PADDING_INFO {
                pszAlgId: BCRYPT_SHA256_ALGORITHM,
            };
            verified = BCryptVerifySignature(
                key,
                Some(&info as *const _ as _),
                &hash,
                sig,
                BCRYPT_PAD_PKCS1,
            )
            .is_ok();
            let _ = BCryptDestroyKey(key);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        verified
    }
}
pub fn launch() -> Option<()> {
    let root = crate::hub::root();
    let config: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("options.json")).ok()?).ok()?;
    let folder = Path::new(config["updates"].as_str()?);
    if !folder.is_absolute() {
        return None;
    }
    let current = version(env!("CARGO_PKG_VERSION"))?;
    let (v, path) = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let v = version(
                name.strip_prefix("Fynvi-")
                    .or_else(|| name.strip_prefix("Luma-"))?
                    .strip_suffix(".exe")?,
            )?;
            (v > current).then_some((v, entry.path()))
        })
        .max()?;
    let v = format!("{}.{}.{}", v[0], v[1], v[2]);
    let signature = path.with_extension("exe.sig");
    if fs::metadata(&signature).ok()?.len() != 384
        || fs::metadata(&path).ok()?.len() > 64 * 1024 * 1024
    {
        return None;
    }
    let exe = fs::read(path).ok()?;
    if !valid(&v, &exe, &fs::read(signature).ok()?) {
        return None;
    }
    let cache = root.join("Releases");
    fs::create_dir_all(&cache).ok()?;
    let file = cache.join(format!("Fynvi-{v}.exe"));
    if !file.exists() {
        let mut handle = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&file)
            .ok()?;
        handle.write_all(&exe).ok()?;
    }
    if fs::read(&file).ok()? != exe {
        return None;
    }
    let mut child = std::process::Command::new(file);
    if let Some(runtime) = crate::runtime::paths("libmpv-2.dll")
        .into_iter()
        .find(|p| p.is_file())
    {
        if let Some(dir) = runtime.parent() {
            child.env("LUMA_INSTALLED_RUNTIME_DIR", dir);
        }
    }
    child.spawn().ok()?;
    Some(())
}
#[test]
fn signed_release() {
    assert!(version("1.10.0") > version("1.9.0"));
    assert!(!valid("1.0.0", b"MZbroken", &[0; 384]));
    if let Ok(exe) = std::env::var("LUMA_SIGNED_TEST") {
        let bytes = fs::read(&exe).unwrap();
        let sig = fs::read(format!("{exe}.sig")).unwrap();
        assert!(valid(env!("CARGO_PKG_VERSION"), &bytes, &sig));
        assert!(!valid("999.0.0", &bytes, &sig));
    }
}
