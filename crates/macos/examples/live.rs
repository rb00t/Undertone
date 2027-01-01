//! Changes this Mac's colors for a few seconds and puts them back. Run by hand:
//! `cargo build && cargo run -p undertone-macos --example live`
use serde_json::{json, Value};
use undertone_core::{MacSetting, System};
use undertone_macos::{wallpaper, Mac};

fn main() {
    let exe = std::env::current_exe().unwrap();
    let mac = Mac::new(exe.parent().unwrap().parent().unwrap().join("undertone-colors")).unwrap();
    let mut failed = false;
    for (setting, new) in [
        (MacSetting::Accent, json!(3)),
        (MacSetting::Accent, json!(-1)),
        (MacSetting::Accent, Value::Null),
        (MacSetting::Highlight, json!("0.500000 0.700000 0.900000 Other")),
        (MacSetting::Highlight, Value::Null),
        (MacSetting::Folder, json!({"tint": 10, "custom": "0.200000 0.600000 0.400000 1.000000"})),
        (MacSetting::Folder, json!({"tint": 0, "custom": null})),
        (MacSetting::Appearance, json!({"dark": false, "auto": false})),
        (MacSetting::Appearance, json!({"dark": true, "auto": true})),
    ] {
        let new = Some(new).filter(|v| !v.is_null());
        let old = mac.mac(setting).unwrap();
        let set = mac.set_mac(setting, new.as_ref());
        let now = mac.mac(setting).unwrap();
        let back = mac.set_mac(setting, old.as_ref());
        let restored = mac.mac(setting).unwrap() == old;
        // With auto on, macOS decides about dark itself.
        let took = now == new
            || matches!((&now, &new), (Some(a), Some(b)) if a["auto"] == true && b["auto"] == true);
        failed |= !(took && restored && set.is_ok() && back.is_ok());
        println!("{setting:?} {new:?}: took {took}, restored {restored} {:?}", set.err().or(back.err()));
        if !took {
            println!("   now {now:?}");
        }
    }
    let mtm = objc2::MainThreadMarker::new().unwrap();
    for d in wallpaper::displays(mtm) {
        println!("{} {:?}", d.name, d.file().and_then(|p| wallpaper::read(p, 400).err()));
    }
    let p = wallpaper::read("/System/Library/Desktop Pictures/iMac Green.heic".as_ref(), 400).unwrap();
    println!("read {}x{}", p.width, p.height);
    println!("ghostty {:?}", mac.app("com.mitchellh.ghostty"));
    std::process::exit(failed.into());
}
