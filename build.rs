use std::{fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for i in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(i.to_le_bytes())
    }
    for y in (0..64i32).rev() {
        for x in 0..64i32 {
            let mut c: u32 = if (x - x.clamp(14, 49)).pow(2) + (y - y.clamp(14, 49)).pow(2) <= 196 {
                0xff111925
            } else {
                0
            };
            for (left, top, right, bottom, color) in [
                (18, 17, 24, 47, 0xff68ead1),
                (30, 17, 48, 23, 0xff83bdfb),
                (30, 30, 41, 36, 0xffa28aff),
            ] {
                let dx = x - x.clamp(left, right);
                let dy = y - y.clamp(top, bottom);
                if dx * dx + dy * dy <= 9 {
                    c = color;
                }
            }
            ico.extend(c.to_le_bytes());
        }
    }
    ico.resize(ico.len() + 512, 0);
    fs::write(out.join("fynvi.ico"), ico).unwrap();
    // Windows requires a compatibility manifest for layered child windows.
    fs::write(
        out.join("glass.manifest"),
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
<supportedOS Id="{4f476546-937d-4fbb-a6c1-2453e3887e67}"/>
<supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
</application></compatibility></assembly>"#,
    )
    .unwrap();
    println!("cargo:rustc-link-arg=/MANIFEST:NO");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let numeric_version = format!(
        "{},{},{},0",
        std::env::var("CARGO_PKG_VERSION_MAJOR").unwrap(),
        std::env::var("CARGO_PKG_VERSION_MINOR").unwrap(),
        std::env::var("CARGO_PKG_VERSION_PATCH").unwrap()
    );
    fs::write(
        out.join("fynvi.rc"),
        format!(
            r#"1 ICON "fynvi.ico"
1 24 "glass.manifest"
1 VERSIONINFO
FILEVERSION {numeric_version}
PRODUCTVERSION {numeric_version}
FILETYPE 1
BEGIN
BLOCK "StringFileInfo"
BEGIN
BLOCK "080904b0"
BEGIN
VALUE "ProductName", "Fynvi\0"
VALUE "FileDescription", "Fynvi for Jellyfin\0"
VALUE "FileVersion", "{version}\0"
VALUE "ProductVersion", "{version}\0"
END
END
BLOCK "VarFileInfo"
BEGIN
VALUE "Translation", 0x809, 1200
END
END"#
        ),
    )
    .unwrap();
    let mut paths: Vec<_> = fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin")
        .into_iter()
        .flatten()
        .flatten()
        .map(|p| p.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .collect();
    paths.sort();
    let rc = paths.pop().unwrap_or("rc.exe".into());
    assert!(Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "fynvi.rc"])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", out.join("fynvi.res").display());
}
