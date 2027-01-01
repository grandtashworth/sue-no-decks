//! Packs the loader for old Windows plugins (crates/plug32) into this program. It is 32-bit code, so
//! it needs `rustup target add i686-unknown-linux-musl`. Without that everything else still works;
//! with PLUG32=need, as for a release, building stops.

use std::path::PathBuf;
use std::process::Command;

const TARGET: &str = "i686-unknown-linux-musl";

fn main() {
    let from = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it")).join("../plug32");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    for f in ["src", "Cargo.toml", "Cargo.lock", ".cargo/config.toml"] {
        println!("cargo:rerun-if-changed={}", from.join(f).display());
    }
    println!("cargo:rerun-if-env-changed=PLUG32");
    let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    c.args(["build", "--release", "--locked", "--target", TARGET, "--target-dir"]).arg(out.join("plug32-target")).current_dir(&from);
    // Those are meant for the program around it.
    for k in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_TARGET", "CARGO_TARGET_DIR"] {
        c.env_remove(k);
    }
    let made = c.status().is_ok_and(|s| s.success());
    let bytes =
        if made { std::fs::read(out.join("plug32-target").join(TARGET).join("release/sue-no-decks-plug32")).unwrap_or_default() } else { vec![] };
    if bytes.is_empty() {
        assert!(std::env::var("PLUG32").as_deref() != Ok("need"), "the loader for Windows plugins couldn't be built: rustup target add {TARGET}");
        println!("cargo:warning=old Windows plugins won't open: rustup target add {TARGET}");
    }
    std::fs::write(out.join("plug32"), bytes).expect("OUT_DIR can be written");
}
