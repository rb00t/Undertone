mod fake;
use fake::*;
use std::sync::Arc;
use undertone_core::*;
use undertone_palette::*;

const BLUE: Rgb = Rgb(30, 90, 200);
const RED: Rgb = Rgb(200, 40, 40);
const GHOSTTY: &str = "Library/Application Support/com.mitchellh.ghostty/config.ghostty";
const THEME: &str = "Library/Application Support/com.mitchellh.ghostty/undertone.conf";

fn apply(e: &mut Engine, color: Rgb, look: Look) -> Vec<Report> {
    let ids = ids(e);
    e.apply(&choice(color, look), &ids).unwrap()
}

fn all_done(reports: &[Report]) {
    assert!(reports.iter().all(|r| r.outcome == Outcome::Done), "{reports:#?}");
}

#[test]
fn apps_that_are_missing_do_not_appear() {
    let e = Engine::open(Fake::empty()).unwrap();
    assert!(e.items().iter().all(|i| i.group == Group::Mac));
    let e = Engine::open(Fake::full()).unwrap();
    assert_eq!(e.items().iter().filter(|i| i.group == Group::Apps && i.ready).count(), 30);
}

#[test]
fn every_app_gets_the_palette_and_everything_comes_back() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    let reports = apply(&mut e, BLUE, Look::Dark);
    all_done(&reports);
    assert_eq!(reports.len(), 34);

    let p = choice(BLUE, Look::Dark);
    let bg = p.dark.background.hex();
    for file in [
        THEME,
        ".config/tmux/undertone.conf",
        ".config/opencode/themes/undertone.json",
        "Library/Preferences/calibre/gui.json",
        "Library/Application Support/Undertone/qbittorrent/config.json",
        ".config/joplin-desktop/userchrome.css",
        ".config/joplin-desktop/userstyle.css",
    ] {
        let color = if file.contains("tmux") { p.dark.surface.hex() } else { bg.clone() };
        assert!(f.text(file).contains(&color), "{file}");
    }
    for file in [
        ".config/opencode/themes/undertone.json",
        "Library/Preferences/calibre/gui.json",
        "Library/Application Support/Undertone/qbittorrent/config.json",
    ] {
        serde_json::from_str::<serde_json::Value>(&f.text(file)).unwrap();
    }
    let x = plist::Value::from_file(
        f.path("Library/Developer/Xcode/UserData/FontAndColorThemes/Undertone (Dark).xccolortheme"),
    )
    .unwrap();
    let x = x.as_dictionary().unwrap();
    assert!(x.contains_key("DVTSourceTextSyntaxFonts"), "fonts are kept");
    assert_ne!(x["DVTSourceTextBackground"].as_string(), Some("1 1 1 1"));
    let settings = f.pref("com.apple.Terminal", "Window Settings").unwrap().unwrap();
    let profile = settings.as_dictionary().unwrap()["Undertone"].as_dictionary().unwrap();
    assert_eq!(profile["Font"].as_data(), Some(&[1u8, 2, 3][..]));
    assert!(!f.log.lock().unwrap().iter().any(|l| l == "signal com.mitchellh.ghostty 31"), "not running");

    all_done(&e.undo().unwrap());
    assert_eq!(f.snapshot(), start);
    assert!(!e.can_undo() && !e.can_restore());
}

#[test]
fn undo_steps_back_through_palettes() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    let blue = f.snapshot();
    apply(&mut e, RED, Look::Light);
    assert_ne!(f.snapshot(), blue);
    // A fresh start must remember everything.
    drop(e);
    let mut e = Engine::open(f.clone()).unwrap();
    all_done(&e.undo().unwrap());
    assert_eq!(f.snapshot(), blue);
    all_done(&e.undo().unwrap());
    assert_eq!(f.snapshot(), start);
}

#[test]
fn restore_goes_all_the_way_back() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    for (c, l) in [(BLUE, Look::Dark), (RED, Look::Light), (BLUE, Look::Light)] {
        apply(&mut e, c, l);
    }
    e.undo().unwrap();
    all_done(&e.restore().unwrap());
    assert_eq!(f.snapshot(), start);
    assert!(!e.can_undo() && !e.can_restore() && e.current().is_none());
}

#[test]
fn restore_still_works_after_many_palettes() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    for i in 0..25 {
        apply(&mut e, Rgb(i * 10, 90, 200), Look::Dark);
    }
    e.restore().unwrap();
    assert_eq!(f.snapshot(), start);
}

#[test]
fn edits_made_later_are_kept_and_reported() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    f.put(".config/opencode/cli.json", "{\"theme\": \"mine\"}");
    f.set_mac(MacSetting::Accent, Some(&2.into())).unwrap();
    let reports = e.undo().unwrap();
    for r in &reports {
        let kept = ["OpenCode", "Accent color"].contains(&r.name.as_str());
        assert_eq!(r.outcome == Outcome::KeptYours, kept, "{r:?}");
    }
    assert_eq!(f.text(".config/opencode/cli.json"), "{\"theme\": \"mine\"}");
    assert_eq!(f.mac(MacSetting::Accent).unwrap(), Some(2.into()));
}

#[test]
fn unrelated_edits_to_the_same_file_survive() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    f.put(GHOSTTY, &f.text(GHOSTTY).replace("font-size = 14", "font-size = 18"));
    all_done(&e.undo().unwrap());
    assert_eq!(f.text(GHOSTTY), "font-size = 18\nconfig-file = ?\"scene.conf\"");
}

#[test]
fn a_change_between_palettes_becomes_the_new_original() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    f.set_mac(MacSetting::Accent, Some(&6.into())).unwrap();
    apply(&mut e, RED, Look::Dark);
    e.restore().unwrap();
    assert_eq!(f.mac(MacSetting::Accent).unwrap(), Some(6.into()));
}

#[test]
fn one_failure_does_not_stop_the_rest() {
    let f = Fake::full();
    let start = f.snapshot();
    f.put("Library/Preferences/calibre/gui.json", "{ broken");
    *f.broken.lock().unwrap() = Some(MacSetting::Accent);
    let mut e = Engine::open(f.clone()).unwrap();
    let reports = apply(&mut e, BLUE, Look::Dark);
    for r in &reports {
        let bad = ["calibre", "Accent color"].contains(&r.name.as_str());
        assert_eq!(r.outcome == Outcome::Failed, bad, "{r:?}");
    }
    assert_eq!(f.text("Library/Preferences/calibre/gui.json"), "{ broken");
    *f.broken.lock().unwrap() = None;
    f.put(
        "Library/Preferences/calibre/gui.json",
        "{\n  \"a\": {\"__class__\": \"bytearray\", \"__value__\": \"AdnQ\"},\n  \"ui_style\": \"system\"\n}",
    );
    all_done(&e.undo().unwrap());
    assert_eq!(f.snapshot(), start);
}

#[test]
fn open_apps_wait_until_they_are_closed() {
    let f = Fake::full();
    let start = f.snapshot();
    let calibre = "net.kovidgoyal.calibre";
    let mut e = Engine::open(f.clone()).unwrap();
    f.running.lock().unwrap().insert(calibre);
    let before = f.text("Library/Preferences/calibre/gui.json");
    let r = apply(&mut e, BLUE, Look::Dark);
    assert!(r.iter().any(|r| r.name == "calibre" && r.outcome == Outcome::NeedsYou));
    assert_eq!(f.text("Library/Preferences/calibre/gui.json"), before);

    f.running.lock().unwrap().clear();
    apply(&mut e, RED, Look::Dark);
    f.running.lock().unwrap().insert(calibre);
    let r = e.restore().unwrap();
    assert!(r.iter().any(|r| r.name == "calibre" && r.outcome == Outcome::NeedsYou));
    assert!(e.can_restore(), "calibre still has to be put back");
    f.running.lock().unwrap().clear();
    all_done(&e.restore().unwrap());
    assert_eq!(f.snapshot(), start);
}

/// Stops the program, in effect, partway through writing.
struct Crash(Arc<Fake>, MacSetting);
impl System for Crash {
    fn home(&self) -> &std::path::Path {
        self.0.home()
    }
    fn pref(&self, d: &str, k: &str) -> Result<Option<plist::Value>> {
        self.0.pref(d, k)
    }
    fn set_pref(&self, d: &str, k: &str, v: Option<&plist::Value>) -> Result<()> {
        self.0.set_pref(d, k, v)
    }
    fn mac(&self, s: MacSetting) -> Result<Option<serde_json::Value>> {
        self.0.mac(s)
    }
    fn set_mac(&self, s: MacSetting, v: Option<&serde_json::Value>) -> Result<()> {
        assert!(s != self.1, "crash");
        self.0.set_mac(s, v)
    }
    fn archive_color(&self, c: Rgb) -> Result<Vec<u8>> {
        self.0.archive_color(c)
    }
    fn app(&self, id: &str) -> Option<AppInfo> {
        self.0.app(id)
    }
    fn tool(&self, n: &str) -> Option<std::path::PathBuf> {
        self.0.tool(n)
    }
    fn run(&self, p: &std::path::Path, a: &[&str]) -> Result<()> {
        self.0.run(p, a)
    }
    fn signal(&self, id: &str, s: i32) -> Result<()> {
        self.0.signal(id, s)
    }
}

#[test]
fn a_crash_halfway_can_be_undone() {
    let f = Fake::full();
    let start = f.snapshot();
    let sys = Arc::new(Crash(f.clone(), MacSetting::Highlight));
    let crashed = std::panic::catch_unwind(|| {
        let mut e = Engine::open(sys).unwrap();
        apply(&mut e, BLUE, Look::Dark);
    });
    assert!(crashed.is_err());
    assert_ne!(f.snapshot(), start);
    let mut e = Engine::open(f.clone()).unwrap();
    all_done(&e.undo().unwrap());
    assert_eq!(f.snapshot(), start);
}

#[test]
fn auto_leaves_light_and_dark_alone() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    let mut c = choice(BLUE, Look::Dark);
    c.auto = true;
    let ids = ids(&e);
    all_done(&e.apply(&c, &ids).unwrap());
    assert_eq!(
        f.mac(MacSetting::Appearance).unwrap(),
        Some(serde_json::json!({"dark": false, "auto": true}))
    );
}

#[test]
fn the_window_and_the_command_line_share_one_history() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut window = Engine::open(f.clone()).unwrap();
    let mut command = Engine::open(f.clone()).unwrap();
    apply(&mut command, BLUE, Look::Dark);
    window.refresh().unwrap();
    assert!(window.can_undo());
    apply(&mut window, RED, Look::Light);
    all_done(&command.restore().unwrap());
    assert_eq!(f.snapshot(), start);
    assert!(window.undo().unwrap().is_empty());
}

#[test]
fn a_setting_macos_ignores_is_reported() {
    let f = Fake::full();
    *f.ignored.lock().unwrap() = Some(MacSetting::Accent);
    f.mac.lock().unwrap().insert(MacSetting::Accent, 6.into());
    let mut e = Engine::open(f.clone()).unwrap();
    for r in apply(&mut e, BLUE, Look::Dark) {
        assert_eq!(r.outcome == Outcome::Failed, r.name == "Accent color", "{r:?}");
    }
}

#[test]
fn nothing_changes_when_the_originals_cannot_be_saved() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    let blue = f.snapshot();
    let saved = f.path("Library/Application Support/Undertone");
    let mode = |m| std::fs::set_permissions(&saved, std::os::unix::fs::PermissionsExt::from_mode(m)).unwrap();
    mode(0o500);
    let ids = ids(&e);
    assert!(e.apply(&choice(RED, Look::Light), &ids).is_err());
    mode(0o700);
    assert_eq!(f.snapshot(), blue);
    all_done(&e.restore().unwrap());
}

fn browser(f: &Fake, file: &str) -> serde_json::Value {
    serde_json::from_str(&f.text(&format!("{file}/Preferences"))).unwrap()
}

#[test]
fn browsers_take_the_accent_in_every_profile() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    let mut pick = choice(BLUE, Look::Dark);
    e.apply(&pick, &["chrome", "helium"]).unwrap();
    let a = pick.dark.accent;
    let color = i32::from_be_bytes([255, a.0, a.1, a.2]);
    for profile in [format!("{CHROME}/Default"), format!("{CHROME}/Profile 1"), format!("{HELIUM}/Default")] {
        let v = browser(&f, &profile);
        assert_eq!(v["browser"]["theme"]["user_color2"], color, "{profile}");
        assert_eq!(v["browser"]["theme"]["color_scheme2"], 2);
        assert_eq!(v["extensions"]["theme"]["id"], "user_color_theme_id");
        assert_eq!(v["extensions"]["theme"]["pack"], "");
    }
    assert_eq!(browser(&f, &format!("{CHROME}/Default"))["z"][0], 1);
    assert_eq!(f.text(&format!("{CHROME}/System Profile/Preferences")), "{}");

    pick.auto = true;
    e.apply(&pick, &["chrome"]).unwrap();
    assert_eq!(browser(&f, &format!("{CHROME}/Default"))["browser"]["theme"]["color_scheme2"], 0);
}

#[test]
fn a_browser_profile_with_an_installed_theme_is_left_alone() {
    let f = Fake::full();
    let theme = r#"{"extensions":{"theme":{"id":"haedlhgpjlnenghemncokafimemdjmbb","pack":"/themes/x"}}}"#;
    let ready =
        |f: &Arc<Fake>| Engine::open(f.clone()).unwrap().items().iter().any(|i| i.id == "chrome" && i.ready);
    let (first, second) =
        (format!("{CHROME}/Default/Preferences"), format!("{CHROME}/Profile 1/Preferences"));
    f.put(&second, theme);
    assert!(ready(&f));
    let mut e = Engine::open(f.clone()).unwrap();
    all_done(&e.apply(&choice(BLUE, Look::Dark), &["chrome"]).unwrap());
    assert_eq!(f.text(&second), theme);
    assert!(f.text(&first).contains("\"pack\""));
    f.put(&first, theme);
    assert!(!ready(&f));
}

#[test]
fn an_open_browser_is_not_touched() {
    let f = Fake::full();
    let start = f.text(&format!("{BRAVE}/Default/Preferences"));
    f.running.lock().unwrap().insert("com.brave.Browser");
    let mut e = Engine::open(f.clone()).unwrap();
    let reports = e.apply(&choice(BLUE, Look::Dark), &["brave"]).unwrap();
    assert_eq!(reports[0].outcome, Outcome::NeedsYou);
    assert_eq!(f.text(&format!("{BRAVE}/Default/Preferences")), start);
}

#[test]
fn a_browser_macos_locks_is_not_mistaken_for_a_new_one() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fake::full();
    let folder = f.path(CHROME);
    let chrome = |f: &Arc<Fake>| {
        Engine::open(f.clone()).unwrap().items().into_iter().find(|i| i.id == "chrome").unwrap()
    };
    let allow = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
    let locked = chrome(&f);
    let reports = Engine::open(f.clone()).unwrap().apply(&choice(BLUE, Look::Dark), &["chrome"]);
    allow(0o700);
    assert!(locked.locked && !locked.ready);
    assert!(reports.unwrap().is_empty());
    assert!(chrome(&f).ready && !chrome(&f).locked);
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(!chrome(&f).ready && !chrome(&f).locked);
}

#[test]
fn open_apps_that_have_to_close_are_named() {
    let f = Fake::full();
    f.running.lock().unwrap().extend(["net.imput.helium", "com.mitchellh.ghostty"]);
    let mut e = Engine::open(f.clone()).unwrap();
    let open: Vec<_> = e.items().into_iter().filter_map(|i| i.open).collect();
    assert_eq!(open.len(), 1);
    assert_eq!((open[0].bundle, open[0].reopen_with), ("net.imput.helium", &["--restore-last-session"][..]));
    f.running.lock().unwrap().clear();
    e.apply(&choice(BLUE, Look::Dark), &["helium", "tmux"]).unwrap();
    assert_eq!(e.undo_ids().into_iter().collect::<Vec<_>>(), ["helium", "tmux"]);
    assert_eq!(e.restore_ids(), e.undo_ids());
}

#[test]
fn open_apps_with_these_colors_already_can_stay_open() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    let (blue, red) = (choice(BLUE, Look::Dark), choice(RED, Look::Dark));
    e.apply(&blue, &["helium", "calibre"]).unwrap();
    f.running.lock().unwrap().extend(["net.imput.helium", "net.kovidgoyal.calibre"]);
    assert!(e.to_close(&blue, &["helium", "calibre"]).is_empty());
    let names: Vec<_> = e.to_close(&red, &["helium"]).iter().map(|a| a.name).collect();
    assert_eq!(names, ["Helium"]);
    let before = f.snapshot();
    all_done(&e.apply(&blue, &["helium", "calibre"]).unwrap());
    assert_eq!(f.snapshot(), before);
    f.running.lock().unwrap().clear();
    e.undo().unwrap();
    assert!(!e.can_undo());
}

/// A Mac whose power goes out while the highlight color is written.
struct PowerCut(Arc<Fake>);

impl System for PowerCut {
    fn home(&self) -> &std::path::Path {
        self.0.home()
    }
    fn pref(&self, d: &str, k: &str) -> Result<Option<plist::Value>> {
        self.0.pref(d, k)
    }
    fn set_pref(&self, d: &str, k: &str, v: Option<&plist::Value>) -> Result<()> {
        self.0.set_pref(d, k, v)
    }
    fn mac(&self, s: MacSetting) -> Result<Option<serde_json::Value>> {
        self.0.mac(s)
    }
    fn set_mac(&self, _: MacSetting, _: Option<&serde_json::Value>) -> Result<()> {
        panic!("power cut")
    }
    fn archive_color(&self, c: Rgb) -> Result<Vec<u8>> {
        self.0.archive_color(c)
    }
    fn app(&self, id: &str) -> Option<AppInfo> {
        self.0.app(id)
    }
    fn tool(&self, n: &str) -> Option<std::path::PathBuf> {
        self.0.tool(n)
    }
    fn run(&self, p: &std::path::Path, a: &[&str]) -> Result<()> {
        self.0.run(p, a)
    }
    fn signal(&self, id: &str, s: i32) -> Result<()> {
        self.0.signal(id, s)
    }
}

#[test]
fn a_power_cut_during_a_later_palette_keeps_the_original() {
    for apply_again in [false, true] {
        let f = Fake::full();
        let original = serde_json::json!("1 1 1 Other");
        f.set_mac(MacSetting::Highlight, Some(&original)).unwrap();
        let red = || choice(Rgb(200, 40, 40), Look::Dark);
        let mut e = Engine::open(f.clone()).unwrap();
        e.apply(&choice(Rgb(30, 90, 200), Look::Dark), &["highlight"]).unwrap();
        let cut = Arc::new(PowerCut(f.clone()));
        let crash = move || Engine::open(cut).unwrap().apply(&red(), &["highlight"]);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(crash)).is_err());
        let mut e = Engine::open(f.clone()).unwrap();
        if apply_again {
            e.apply(&choice(Rgb(30, 160, 60), Look::Dark), &["highlight"]).unwrap();
        }
        all_done(&e.restore().unwrap());
        assert_eq!(f.mac(MacSetting::Highlight).unwrap(), Some(original));
    }
}

#[test]
fn an_app_saving_its_settings_again_does_not_count_as_a_change() {
    let file = "Library/Preferences/calibre/gui.json";
    let f = Fake::full();
    let data = |f: &Fake| serde_json::from_str::<serde_json::Value>(&f.text(file)).unwrap();
    let before = data(&f);
    let mut e = Engine::open(f.clone()).unwrap();
    e.apply(&choice(Rgb(30, 90, 200), Look::Dark), &["calibre"]).unwrap();
    f.put(file, &serde_json::to_string(&data(&f)).unwrap());
    all_done(&e.restore().unwrap());
    assert_eq!(data(&f), before);
}

#[test]
fn deleting_the_text_above_undertones_part_is_fine() {
    let file = ".config/joplin-desktop/userstyle.css";
    let f = Fake::full();
    let own = f.text(file);
    assert!(!own.ends_with('\n'));
    let mut e = Engine::open(f.clone()).unwrap();
    e.apply(&choice(Rgb(30, 90, 200), Look::Dark), &["joplin"]).unwrap();
    f.put(file, f.text(file).strip_prefix(&own).unwrap().trim_start());
    e.undo().unwrap();
    assert!(!f.path(file).exists() || f.text(file).is_empty());
}

#[test]
fn a_link_to_a_file_that_was_missing_stays() {
    let f = Fake::full();
    let link = f.path(".tmux.conf");
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("dotfiles/tmux.conf", &link).unwrap();
    let mut e = Engine::open(f.clone()).unwrap();
    e.apply(&choice(Rgb(30, 90, 200), Look::Dark), &["tmux"]).unwrap();
    assert!(f.path("dotfiles/tmux.conf").exists());
    e.undo().unwrap();
    assert!(std::fs::read_link(&link).is_ok() && !f.path("dotfiles/tmux.conf").exists());
}

#[test]
fn a_value_set_by_hand_wins_even_if_an_older_palette_used_it() {
    let accent = |f: &Fake| f.mac(MacSetting::Accent).unwrap();
    for (then_green, back) in [(false, false), (true, false), (true, true)] {
        let f = Fake::full();
        let mut e = Engine::open(f.clone()).unwrap();
        let apply = |e: &mut Engine, c| e.apply(&choice(c, Look::Dark), &["accent"]).unwrap();
        apply(&mut e, BLUE);
        let blue = accent(&f);
        apply(&mut e, RED);
        assert_ne!(accent(&f), blue);
        f.set_mac(MacSetting::Accent, blue.as_ref()).unwrap();
        if then_green {
            apply(&mut e, Rgb(30, 160, 60));
        }
        let _ = if back { e.undo() } else { e.restore() }.unwrap();
        assert_eq!(accent(&f), blue, "{then_green} {back}");
    }
}

#[test]
fn applying_the_same_palette_again_adds_no_step() {
    let f = Fake::full();
    let before = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    let c = choice(Rgb(20, 130, 130), Look::Dark);
    for _ in 0..3 {
        e.apply(&c, &["vscode", "obsidian", "kitty"]).unwrap();
    }
    e.undo().unwrap();
    assert!(!e.can_undo());
    assert_eq!(f.snapshot().0, before.0);
}

const HISTORY: &str = "Library/Application Support/Undertone/state.json";

#[test]
fn history_saves_each_value_once() {
    let f = Fake::full();
    let mut e = Engine::open(f.clone()).unwrap();
    for i in 0..6 {
        apply(&mut e, if i % 2 == 0 { BLUE } else { RED }, Look::Dark);
    }
    let saved: serde_json::Value = serde_json::from_str(&f.text(HISTORY)).unwrap();
    let values = saved["values"].as_array().unwrap();
    for (i, v) in values.iter().enumerate() {
        assert!(!values[..i].contains(v), "{v}");
    }
    assert_eq!(saved["history"].as_array().unwrap().len(), 6);
}

/// The way version 0.1 saved the same history, with every value written out in place.
fn old_form(text: &str) -> String {
    let saved: serde_json::Value = serde_json::from_str(text).unwrap();
    let change = |c: &serde_json::Value| {
        let value = |k: &str| c[k].as_u64().map(|i| saved["values"][i as usize].clone());
        serde_json::json!({
            "item": c["item"], "resource": c["resource"], "before": value("before"), "after": value("after"),
        })
    };
    let list = |l: &serde_json::Value| l.as_array().unwrap().iter().map(change).collect::<Vec<_>>();
    let steps: Vec<_> = saved["history"].as_array().unwrap().iter().map(list).collect();
    let ledger: serde_json::Map<_, _> =
        list(&saved["originals"]).into_iter().map(|c| (c["resource"].to_string(), c)).collect();
    serde_json::json!({"labels": saved["labels"], "steps": steps, "ledger": ledger}).to_string()
}

#[test]
fn history_from_the_first_version_still_undoes_and_restores() {
    let f = Fake::full();
    let start = f.snapshot();
    let mut e = Engine::open(f.clone()).unwrap();
    apply(&mut e, BLUE, Look::Dark);
    let first = f.snapshot();
    apply(&mut e, RED, Look::Dark);
    let old = old_form(&f.text(HISTORY));
    assert!(old.len() > f.text(HISTORY).len());

    f.put(HISTORY, &old);
    let mut e = Engine::open(f.clone()).unwrap();
    all_done(&e.undo().unwrap());
    assert!(f.snapshot() == first);
    // Undo saved it the new way. It has to read the same after that.
    assert!(f.text(HISTORY).starts_with("{\"format\":"));
    let mut e = Engine::open(f.clone()).unwrap();
    all_done(&e.restore().unwrap());
    assert!(f.snapshot() == start);
}

#[test]
fn history_from_a_newer_version_is_left_alone() {
    let f = Fake::full();
    let newer = r#"{"format":99,"labels":[],"values":[],"history":[],"originals":[]}"#;
    f.put(HISTORY, newer);
    let why = Engine::open(f.clone()).err().unwrap();
    assert!(why.contains("newer version"), "{why}");
    assert_eq!(f.text(HISTORY), newer);
}
