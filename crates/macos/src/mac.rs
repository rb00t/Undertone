use crate::prefs::{self, GLOBAL};
use objc2_app_kit::{NSColor, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSBundle, NSKeyedArchiver, NSString};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use undertone_core::{AppInfo, MacSetting, Result, System};
use undertone_palette::Rgb;

pub struct Mac {
    home: PathBuf,
    helper: PathBuf,
    supported: OnceLock<Vec<String>>,
}

/// Folder tints in the order macOS numbers them.
const TINTS: [&str; 11] =
    ["None", "Hardware", "Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink", "Graphite", "Other"];

impl Mac {
    /// `helper` is the path of `undertone-colors`.
    pub fn new(helper: PathBuf) -> Result<Mac> {
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        Ok(Mac { home: home.ok_or("your home folder wasn't found")?, helper, supported: OnceLock::new() })
    }

    /// True when the Mac is in dark mode right now.
    pub fn is_dark(&self) -> bool {
        string(GLOBAL, "AppleInterfaceStyle").ok().flatten().as_deref() == Some("Dark")
    }

    fn supports(&self, name: &str) -> Result<()> {
        let list = self.supported.get_or_init(|| {
            let out = Command::new(&self.helper).arg("check").stdin(Stdio::null()).output();
            let out = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            out.lines().map(str::to_string).collect()
        });
        let found = list.iter().any(|n| n == name);
        found.then_some(()).ok_or_else(|| "not available on this version of macOS".into())
    }

    fn color(&self, args: &[&str]) -> Result<()> {
        let out = Command::new(&self.helper)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("Undertone's color helper didn't start: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() { "macOS stopped the color change".into() } else { why })
    }
}

fn string(domain: &str, key: &str) -> Result<Option<String>> {
    Ok(prefs::get(domain, key)?.and_then(|v| v.into_string()))
}

impl System for Mac {
    fn home(&self) -> &Path {
        &self.home
    }

    fn pref(&self, domain: &str, key: &str) -> Result<Option<plist::Value>> {
        prefs::get(domain, key)
    }

    fn set_pref(&self, domain: &str, key: &str, value: Option<&plist::Value>) -> Result<()> {
        prefs::set(domain, key, value)
    }

    fn mac(&self, setting: MacSetting) -> Result<Option<Value>> {
        match setting {
            MacSetting::Appearance => {
                self.supports("appearance")?;
                let auto = prefs::get(GLOBAL, "AppleInterfaceStyleSwitchesAutomatically")?;
                let auto = auto.and_then(|v| v.as_boolean()).unwrap_or(false);
                Ok(Some(json!({"dark": self.is_dark(), "auto": auto})))
            }
            MacSetting::Accent => {
                self.supports("accent")?;
                Ok(prefs::get(GLOBAL, "AppleAccentColor")?
                    .and_then(|v| v.as_signed_integer())
                    .map(Value::from))
            }
            MacSetting::Highlight => {
                self.supports("highlight")?;
                Ok(string(GLOBAL, "AppleHighlightColor")?.map(Value::from))
            }
            MacSetting::Folder => {
                self.supports("folder")?;
                let name = string(GLOBAL, "AppleIconAppearanceTintColor")?;
                let tint = match name {
                    None => 0,
                    Some(n) => {
                        TINTS.iter().position(|t| *t == n).ok_or("macOS uses an unknown folder color")?
                    }
                };
                let custom = string(GLOBAL, "AppleIconAppearanceCustomTintColor")?;
                Ok(Some(json!({"tint": tint, "custom": custom})))
            }
        }
    }

    fn set_mac(&self, setting: MacSetting, value: Option<&Value>) -> Result<()> {
        let odd = "Undertone saved a color it can't read back";
        match setting {
            MacSetting::Appearance => {
                let flag = |k: &str| value.and_then(|v| v[k].as_bool()).map(|b| if b { "1" } else { "0" });
                self.color(&["appearance", flag("dark").ok_or(odd)?, flag("auto").ok_or(odd)?])
            }
            MacSetting::Accent => {
                let code = value.map(|v| v.as_i64().ok_or(odd)).transpose()?;
                self.color(&["accent", &code.map_or("none".into(), |c| c.to_string())])?;
                // Multicolor is stored as no accent at all.
                if code.is_none() && prefs::get(GLOBAL, "AppleAccentColor")?.is_some() {
                    prefs::set(GLOBAL, "AppleAccentColor", None)?;
                }
                Ok(())
            }
            MacSetting::Highlight => {
                self.color(&["highlight", value.map_or(Some("none"), Value::as_str).ok_or(odd)?])
            }
            MacSetting::Folder => {
                let value = value.ok_or(odd)?;
                let tint = value["tint"].as_u64().ok_or(odd)?.to_string();
                let mut args = vec!["folder", &tint];
                args.extend(value["custom"].as_str().unwrap_or_default().split_whitespace());
                self.color(&args)
            }
        }
    }

    fn archive_color(&self, color: Rgb) -> Result<Vec<u8>> {
        let [r, g, b] = color.unit();
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0);
        let data =
            unsafe { NSKeyedArchiver::archivedDataWithRootObject_requiringSecureCoding_error(&color, true) };
        Ok(data.map_err(|e| e.localizedDescription().to_string())?.to_vec())
    }

    fn app(&self, bundle_id: &str) -> Option<AppInfo> {
        let id = NSString::from_str(bundle_id);
        let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&id)?;
        let path = PathBuf::from(url.path()?.to_string());
        let version = NSBundle::bundleWithURL(&url)
            .and_then(|b| b.objectForInfoDictionaryKey(&NSString::from_str("CFBundleShortVersionString")))
            .and_then(|v| v.downcast::<NSString>().ok())
            .map(|v| v.to_string())
            .unwrap_or_default();
        let running = !crate::apps::running(bundle_id).is_empty();
        Some(AppInfo { path, version, running })
    }

    fn tool(&self, name: &str) -> Option<PathBuf> {
        ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/run/current-system/sw/bin", "/usr/bin"]
            .into_iter()
            .map(PathBuf::from)
            // Where Cargo, mise, bob and fzf's own installer put programs.
            .chain(
                [
                    ".local/bin",
                    ".nix-profile/bin",
                    ".cargo/bin",
                    ".fzf/bin",
                    ".local/share/mise/shims",
                    ".local/share/bob/nvim-bin",
                ]
                .map(|p| self.home.join(p)),
            )
            .map(|folder| folder.join(name))
            .find(|p| p.is_file())
    }

    fn run(&self, program: &Path, args: &[&str]) -> Result<()> {
        let out =
            Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().into())
        }
    }

    fn signal(&self, bundle_id: &str, signal: i32) -> Result<()> {
        let apps =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle_id));
        for app in apps.iter() {
            let pid = app.processIdentifier();
            // -1 would signal everything this user owns.
            if pid > 0 && unsafe { libc::kill(pid, signal) } != 0 {
                return Err("the app didn't respond".into());
            }
        }
        Ok(())
    }
}
