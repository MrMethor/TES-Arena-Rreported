//! What Windows shows of arena.exe: its icon, a file the release's script names in `PORT_ICON`, and its name. A Linux program has
//! no icon of its own: its window is given one, and `PORT_ICON` names its pixels (`tools/window-icon.sh`). The icon is the
//! game's own and isn't in the repository; a build without it has none.

use std::path::PathBuf;
use std::process::Command;

const NAME: &str = "The Elder Scrolls I: Arena";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PORT_ICON");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo names it"));
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let icon = std::env::var("PORT_ICON").ok();
    let pixels = match &icon {
        Some(icon) if system == "linux" => std::fs::read(icon).expect("PORT_ICON's pixels are read"),
        _ => Vec::new(),
    };
    std::fs::write(out.join("icon.argb"), pixels).expect("the icon's pixels are written");
    let Some(icon) = icon else { return };
    println!("cargo:rerun-if-changed={icon}");
    if system != "windows" {
        return;
    }
    let (script, object) = (out.join("arena.rc"), out.join("arena.res.o"));
    let version = env!("CARGO_PKG_VERSION");
    let text = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "{NAME}"
      VALUE "ProductName", "{NAME}"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "OriginalFilename", "arena.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        numbers = version.replace('.', ",")
    );
    std::fs::write(&script, text).expect("the script is written");
    let made = Command::new("x86_64-w64-mingw32-windres").arg(&script).arg("-o").arg(&object).status();
    assert!(made.is_ok_and(|s| s.success()), "windres makes the program's resources of {icon}");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
