//! Changes macOS colors with calls Apple doesn't document.
//!
//! It runs as its own short-lived program, so a crash here can't take the app down. Each call is
//! checked before use: if a macOS update changes one, that setting is reported as unavailable.
//! The approach follows Scene's helper (MIT, github.com/InsaneArts/Scene).
//!
//!   undertone-colors check
//!   undertone-colors appearance <dark: 0|1> <auto: 0|1>
//!   undertone-colors accent <-1..6|none>
//!   undertone-colors highlight <text|none>
//!   undertone-colors folder <tint: 0..10> [r g b a]
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSDistributedNotificationCenter, NSString, NSUserDefaults};
use std::ffi::{c_char, c_void, CStr};
use std::process::ExitCode;
use std::time::Duration;

type Outcome = Result<(), &'static str>;
type GetInt = unsafe extern "C" fn() -> i32;
type GetBool = unsafe extern "C" fn() -> bool;
type SetTheme = unsafe extern "C" fn(i32, i32);
type SetBool = unsafe extern "C" fn(bool);
type SetAccent = unsafe extern "C" fn(isize, bool);

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> *mut c_void;
}

extern "C" {
    fn object_getClass(object: *const AnyObject) -> *const AnyClass;
    fn class_getInstanceMethod(class: *const AnyClass, name: Sel) -> *const c_void;
    fn method_getTypeEncoding(method: *const c_void) -> *const c_char;
}

const APPKIT: &CStr = c"/System/Library/Frameworks/AppKit.framework/AppKit";
const SKYLIGHT: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";

/// Looks a function up by name. `T` must be the matching function pointer type.
unsafe fn function<T: Copy>(library: &CStr, name: &CStr) -> Option<T> {
    assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
    let handle = libc::dlopen(library.as_ptr(), libc::RTLD_NOW);
    if handle.is_null() {
        return None;
    }
    let pointer = libc::dlsym(handle, name.as_ptr());
    (!pointer.is_null()).then(|| std::mem::transmute_copy(&pointer))
}

struct Theme {
    get: GetInt,
    set: SetTheme,
    get_auto: GetBool,
    set_auto: SetBool,
}

unsafe fn theme() -> Option<Theme> {
    Some(Theme {
        get: function(SKYLIGHT, c"SLSGetAppearanceThemeLegacy")?,
        set: function(SKYLIGHT, c"SLSSetAppearanceThemeNotifying")?,
        get_auto: function(SKYLIGHT, c"SLSGetAppearanceThemeSwitchesAutomatically")?,
        set_auto: function(SKYLIGHT, c"SLSSetAppearanceThemeSwitchesAutomatically")?,
    })
}

unsafe fn accent() -> Option<SetAccent> {
    function(APPKIT, c"NSColorSetUserAccentColor")
}

/// The icon style class, if every method still has the shape we expect.
unsafe fn icons() -> Option<&'static AnyClass> {
    libc::dlopen(SKYLIGHT.as_ptr(), libc::RTLD_NOW);
    let class = AnyClass::get(c"SLSIconAppearanceConfiguration")?;
    let matches = |class: *const AnyClass, name: Sel, shape: &CStr| {
        let method = class_getInstanceMethod(class, name);
        !method.is_null() && CStr::from_ptr(method_getTypeEncoding(method)) == shape
    };
    let meta = object_getClass(std::ptr::from_ref(class).cast());
    let all = matches(meta, sel!(fetchCurrentIconAppearanceConfiguration), c"@16@0:8")
        && matches(class, sel!(iconTintColorName), c"I16@0:8")
        && matches(class, sel!(setIconTintColorName:), c"v20@0:8I16")
        && matches(class, sel!(setOtherIconTintColor:), c"v24@0:8^{CGColor=}16")
        && matches(class, sel!(save), c"v16@0:8");
    all.then_some(class)
}

fn settle() {
    std::thread::sleep(Duration::from_millis(150));
}

fn set_theme(dark: bool, auto: bool) -> Outcome {
    unsafe {
        let t = theme().ok_or("not available on this version of macOS")?;
        (t.set_auto)(auto);
        if !auto {
            (t.set)(dark.into(), 0);
        }
        settle();
        let ok = (t.get_auto)() == auto && (auto || ((t.get)() == 1) == dark);
        ok.then_some(()).ok_or("macOS didn't switch between light and dark")
    }
}

fn set_accent(code: Option<isize>) -> Outcome {
    unsafe {
        let set = accent().ok_or("not available on this version of macOS")?;
        // -2 is multicolor, the setting of a new Mac.
        set(code.unwrap_or(-2), true);
    }
    settle();
    Ok(())
}

fn set_highlight(value: Option<&str>) -> Outcome {
    let defaults = NSUserDefaults::standardUserDefaults();
    let global = NSString::from_str("NSGlobalDomain");
    let key = NSString::from_str("AppleHighlightColor");
    unsafe {
        let domain: *mut AnyObject = msg_send![&*defaults, persistentDomainForName: &*global];
        if domain.is_null() {
            return Err("couldn't read the macOS settings");
        }
        let domain: *mut AnyObject = msg_send![domain, mutableCopy];
        match value {
            Some(v) => {
                let v = NSString::from_str(v);
                let _: () = msg_send![domain, setObject: &*v, forKey: &*key];
            }
            None => {
                let _: () = msg_send![domain, removeObjectForKey: &*key];
            }
        }
        let _: () = msg_send![&*defaults, setPersistentDomain: domain, forName: &*global];
        let _: bool = msg_send![&*defaults, synchronize];
        let center = NSDistributedNotificationCenter::defaultCenter();
        for name in ["AppleColorPreferencesChangedNotification", "AppleAquaColorVariantChanged"] {
            let name = NSString::from_str(name);
            let nothing: *const AnyObject = std::ptr::null();
            let _: () = msg_send![&*center, postNotificationName: &*name, object: nothing, userInfo: nothing, deliverImmediately: true];
        }
    }
    settle();
    Ok(())
}

fn set_folder(tint: u32, custom: Option<[f64; 4]>) -> Outcome {
    unsafe {
        let class = icons().ok_or("not available on this version of macOS")?;
        let config: *mut AnyObject = msg_send![class, fetchCurrentIconAppearanceConfiguration];
        if config.is_null() {
            return Err("macOS didn't share its folder color");
        }
        let _: () = msg_send![config, setIconTintColorName: tint];
        if let Some([r, g, b, a]) = custom {
            let color = CGColorCreateSRGB(r, g, b, a);
            let send: unsafe extern "C" fn(*mut AnyObject, Sel, *mut c_void) =
                std::mem::transmute(objc2::ffi::objc_msgSend as *const c_void);
            send(config, sel!(setOtherIconTintColor:), color);
        }
        let _: () = msg_send![config, save];
        settle();
        let now: *mut AnyObject = msg_send![class, fetchCurrentIconAppearanceConfiguration];
        let now: u32 = msg_send![now, iconTintColorName];
        (now == tint).then_some(()).ok_or("macOS didn't change the folder color")
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let usage = "unknown command";
    let result = match args[..] {
        ["check"] => {
            let found = unsafe {
                [
                    ("appearance", theme().is_some()),
                    ("accent", accent().is_some()),
                    ("highlight", true),
                    ("folder", icons().is_some()),
                ]
            };
            for (name, _) in found.iter().filter(|f| f.1) {
                println!("{name}");
            }
            Ok(())
        }
        ["appearance", dark, auto] => set_theme(dark == "1", auto == "1"),
        ["accent", "none"] => set_accent(None),
        ["accent", code] => match code.parse() {
            Ok(code) if (-1..=6).contains(&code) => set_accent(Some(code)),
            _ => Err(usage),
        },
        ["highlight", "none"] => set_highlight(None),
        ["highlight", value] => set_highlight(Some(value)),
        ["folder", tint, ref rest @ ..] => {
            let parts: Option<Vec<f64>> =
                rest.iter().map(|p| p.parse().ok().filter(|v| (0.0..=1.0).contains(v))).collect();
            match (tint.parse(), parts.as_deref()) {
                (Ok(tint @ 0..=10), Some([])) => set_folder(tint, None),
                (Ok(tint @ 0..=10), Some(&[r, g, b, a])) => set_folder(tint, Some([r, g, b, a])),
                _ => Err(usage),
            }
        }
        _ => Err(usage),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
