//! What each app's files look like after a palette, read the way the app would.
mod fake;
use fake::*;
use serde_json::Value;
use undertone_core::*;
use undertone_palette::*;

const SUPPORT: &str = "Library/Application Support";
const TEAL: Rgb = Rgb(20, 130, 130);

/// JSON with comments and trailing commas, as VS Code, Zed and Sublime Text allow.
fn relaxed(text: &str) -> Value {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
    let text = lines.join("\n").replace(",\n}", "\n}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn apply(f: &std::sync::Arc<Fake>, ids: &[&str], choice: &Choice) -> Engine {
    let mut e = Engine::open(f.clone()).unwrap();
    for r in e.apply(choice, ids).unwrap() {
        assert_eq!(r.outcome, Outcome::Done, "{r:?}");
    }
    e
}

#[test]
fn editors_keep_the_persons_settings() {
    let f = Fake::full();
    let c = choice(TEAL, Look::Dark);
    apply(&f, &["vscode", "cursor", "zed", "sublime"], &c);
    let s = relaxed(&f.text(&format!("{SUPPORT}/Code/User/settings.json")));
    assert_eq!(s["editor.fontSize"], 13);
    assert_eq!(s["workbench.colorTheme"], "Dark Modern");
    assert_eq!(s["window.autoDetectColorScheme"], false);
    let colors = &s["workbench.colorCustomizations"];
    assert_eq!(colors["editor.background"], "#101010");
    assert_eq!(colors["[Default Dark Modern][Dark Modern]"]["editor.background"], c.dark.background.hex());
    assert_eq!(colors["[Default Light Modern][Light Modern]"]["editor.background"], c.light.background.hex());
    relaxed(&f.text(&format!("{SUPPORT}/Cursor/User/settings.json")));
    let s = relaxed(&f.text(".config/zed/settings.json"));
    assert_eq!((&s["vim_mode"], &s["theme"]["mode"]), (&true.into(), &"dark".into()));
    let s = relaxed(&f.text(&format!("{SUPPORT}/Sublime Text/Packages/User/Preferences.sublime-settings")));
    assert_eq!((&s["font_size"], &s["color_scheme"]), (&12.into(), &"auto".into()));
}

#[test]
fn iterm_keeps_the_persons_profile_as_the_parent() {
    let f = Fake::full();
    let mut e = apply(&f, &["iterm"], &choice(TEAL, Look::Dark));
    e.apply(&choice(Rgb(200, 40, 40), Look::Dark), &["iterm"]).unwrap();
    let file = format!("{SUPPORT}/iTerm2/DynamicProfiles/undertone.json");
    let v: Value = serde_json::from_str(&f.text(&file)).unwrap();
    assert_eq!(v["Profiles"][0]["Dynamic Profile Parent GUID"], "MY-GUID");
    assert!(v["Profiles"][0]["Ansi 15 Color (Light)"].is_object());
}

#[test]
fn lists_keep_what_the_person_added() {
    let f = Fake::full();
    apply(&f, &["obsidian", "alacritty"], &choice(TEAL, Look::Dark));
    let v: Value = serde_json::from_str(&f.text("Notes/.obsidian/appearance.json")).unwrap();
    assert_eq!(v["enabledCssSnippets"], serde_json::json!(["mine", "undertone"]));
    assert!(!f.path("Gone").exists());
    let text = f.text(".config/alacritty/alacritty.toml");
    assert!(
        text.starts_with("# mine\n[general]\nimport = [ \"~/a.toml\"") && text.contains("] # theme\n"),
        "{text}"
    );
    assert!(text.contains("undertone.toml") && text.contains("size = 13.0"), "{text}");
}

#[test]
fn alacritty_works_with_no_file_and_says_when_its_own_colors_win() {
    let f = Fake::full();
    let config = ".config/alacritty/alacritty.toml";
    let item = |f: &std::sync::Arc<Fake>| {
        Engine::open(f.clone()).unwrap().items().into_iter().find(|i| i.id == "alacritty").unwrap()
    };
    f.put(config, "[colors.primary]\nbackground = \"#000000\"\n");
    assert!(!item(&f).ready);
    f.put(config, "import = [\"x.toml\"]\n[window]\nopacity = 1\n");
    let start = f.text(config);
    let mut e = apply(&f, &["alacritty"], &choice(TEAL, Look::Dark));
    assert!(f.text(config).starts_with("import = [\"x.toml\", "), "{}", f.text(config));
    e.undo().unwrap();
    assert_eq!(f.text(config), start);
    std::fs::remove_file(f.path(config)).unwrap();
    let mut e = apply(&f, &["alacritty"], &choice(TEAL, Look::Dark));
    assert!(f.text(config).contains("[general]\nimport = ["));
    e.undo().unwrap();
    assert!(!f.path(config).exists());
}

#[test]
fn wezterm_leaves_an_existing_program_alone() {
    let f = Fake::full();
    let own = "local wezterm = require 'wezterm'\nreturn {}\n";
    f.put(".wezterm.lua", own);
    apply(&f, &["wezterm"], &choice(TEAL, Look::Dark));
    assert_eq!(f.text(".wezterm.lua"), own);
    assert!(f.text(".config/wezterm/colors/undertone.toml").contains("ansi = [\"#"));
}

#[test]
fn the_look_decides_where_an_app_has_only_one() {
    for (look, parent) in [(Look::Light, "com.obsproject.Yami.Light"), (Look::Dark, "com.obsproject.Yami")] {
        let f = Fake::full();
        let c = choice(TEAL, look);
        apply(&f, &["obs", "kitty", "bat", "btop"], &c);
        let theme = f.text(&format!("{SUPPORT}/obs-studio/themes/Undertone.ovt"));
        assert!(theme.contains(&format!("extends: '{parent}'")));
        assert!(f.text(&format!("{SUPPORT}/obs-studio/user.ini")).contains("\nTheme=io.github.undertone\n"));
        assert!(f.text(".config/btop/btop.conf").contains("\ncolor_theme = \"undertone\"\ntruecolor"));
        let bg = c.palette().background.hex();
        for file in [
            ".config/kitty/undertone.conf",
            ".config/bat/themes/Undertone.tmTheme",
            ".config/btop/themes/undertone.theme",
        ] {
            assert!(f.text(file).contains(&bg), "{file}");
        }
        assert!(f.text(".config/kitty/dark-theme.auto.conf").contains(&c.dark.background.hex()));
    }
}

#[test]
fn firefox_reads_only_profiles_that_exist() {
    let f = Fake::full();
    apply(&f, &["firefox"], &choice(TEAL, Look::Dark));
    let profile = format!("{SUPPORT}/Firefox/Profiles/a.default");
    let js = f.text(&format!("{profile}/user.js"));
    assert!(
        js.starts_with("user_pref(\"mine\", true);\n/* >>>") && js.contains("stylesheets\", true);"),
        "{js}"
    );
    assert!(f.text(&format!("{profile}/chrome/userChrome.css")).contains("light-dark("));
    // The sheet that could reach websites is limited to the browser's own pages.
    let pages = f.text(&format!("{profile}/chrome/userContent.css"));
    assert_eq!(pages.lines().nth(1), Some("@-moz-document url-prefix(\"about:\") {"));
    assert!(!f.path(&format!("{SUPPORT}/Firefox/Profiles/gone")).exists());
}

#[test]
fn vivaldi_keeps_the_persons_themes() {
    let f = Fake::full();
    let c = choice(TEAL, Look::Dark);
    let mut e = apply(&f, &["vivaldi"], &c);
    e.apply(&c, &["vivaldi"]).unwrap();
    let file = format!("{SUPPORT}/Vivaldi/Default/Preferences");
    let v: Value = serde_json::from_str(&f.text(&file)).unwrap();
    let ids: Vec<_> = v["vivaldi"]["themes"]["user"].as_array().unwrap().iter().map(|t| &t["id"]).collect();
    assert_eq!(ids, ["mine", "Undertone Light", "Undertone Dark"]);
    assert_eq!(v["vivaldi"]["themes"]["current"], "Undertone Dark");
}

#[test]
fn kitty_settings_in_the_mac_folder_stay_in_charge() {
    let f = Fake::full();
    std::fs::remove_dir_all(f.path(".config/kitty")).unwrap();
    f.put("Library/Preferences/kitty/kitty.conf", "font_size 13\n");
    apply(&f, &["kitty"], &choice(TEAL, Look::Dark));
    assert!(f.text("Library/Preferences/kitty/kitty.conf").contains("include undertone.conf"));
    assert!(!f.path(".config/kitty").exists());
}

#[test]
fn iterm_works_after_its_profile_file_was_deleted() {
    let f = Fake::full();
    let c = choice(TEAL, Look::Dark);
    let mut e = apply(&f, &["iterm"], &c);
    let first: plist::Dictionary = [("Guid".to_string(), plist::Value::from("FIRST"))].into_iter().collect();
    f.set_pref("com.googlecode.iterm2", "New Bookmarks", Some(&plist::Value::Array(vec![first.into()])))
        .unwrap();
    let file = format!("{SUPPORT}/iTerm2/DynamicProfiles/undertone.json");
    std::fs::remove_file(f.path(&file)).unwrap();
    assert_eq!(e.apply(&c, &["iterm"]).unwrap()[0].outcome, Outcome::Done);
    assert!(f.text(&file).contains("\"FIRST\""));
}

/// The person adds something to a list that Undertone is also in. Going back takes out only ours.
#[test]
fn lists_changed_in_the_meantime_lose_only_our_entry() {
    let alacritty = ".config/alacritty/alacritty.toml";
    let obsidian = "Notes/.obsidian/appearance.json";
    let vivaldi = &format!("{SUPPORT}/Vivaldi/Default/Preferences");
    for again in [false, true] {
        let f = Fake::full();
        let c = choice(TEAL, Look::Dark);
        let ids = ["obsidian", "alacritty", "vivaldi"];
        let mut e = apply(&f, &ids, &c);
        f.put(obsidian, r#"{"enabledCssSnippets": ["mine", "undertone", "new"]}"#);
        f.put(alacritty, &f.text(alacritty).replace("import = [", "import = [\"new.toml\", "));
        f.put(vivaldi, &f.text(vivaldi).replace(r#"[{"id":"mine"}"#, r#"[{"id":"new"},{"id":"mine"}"#));
        if again {
            e.apply(&choice(Rgb(200, 40, 40), Look::Dark), &ids).unwrap();
        }
        let reports = e.restore().unwrap();
        assert!(reports.iter().all(|r| r.outcome == Outcome::Done), "{reports:?}");
        let v: Value = serde_json::from_str(&f.text(obsidian)).unwrap();
        assert_eq!(v["enabledCssSnippets"], serde_json::json!(["mine", "new"]), "{again}");
        let v: Value = serde_json::from_str(&f.text(vivaldi)).unwrap();
        assert_eq!(v["vivaldi"]["themes"]["user"], serde_json::json!([{"id": "new"}, {"id": "mine"}]));
        let text = f.text(alacritty);
        assert!(
            text.contains("new.toml") && text.contains("a.toml") && !text.contains("undertone"),
            "{text}"
        );
    }
}

#[test]
fn one_step_back_keeps_our_entry_in_a_changed_list() {
    let f = Fake::full();
    let mut e = apply(&f, &["obsidian"], &choice(TEAL, Look::Dark));
    e.apply(&choice(Rgb(200, 40, 40), Look::Dark), &["obsidian"]).unwrap();
    let list = r#"{"enabledCssSnippets": ["undertone", "new"]}"#;
    f.put("Notes/.obsidian/appearance.json", list);
    e.undo().unwrap();
    assert_eq!(f.text("Notes/.obsidian/appearance.json"), list);
    // Restoring afterwards still has to take our entry out.
    e.restore().unwrap();
    let v: Value = serde_json::from_str(&f.text("Notes/.obsidian/appearance.json")).unwrap();
    assert_eq!(v["enabledCssSnippets"], serde_json::json!(["new"]));
    assert!(!f.path("Notes/.obsidian/snippets/undertone.css").exists());
}

#[test]
fn every_vs_code_profile_gets_the_colors() {
    let f = Fake::full();
    let profile = |name: &str| format!("{SUPPORT}/Code/User/profiles/{name}/settings.json");
    f.put(&profile("work"), "{\n  \"editor.fontSize\": 15\n}\n");
    f.put(&profile("broken"), "{ nope");
    std::fs::create_dir_all(f.path(&format!("{SUPPORT}/Code/User/profiles/shared"))).unwrap();
    let mut e = apply(&f, &["vscode"], &choice(TEAL, Look::Dark));
    assert_eq!(relaxed(&f.text(&profile("work")))["workbench.colorTheme"], "Dark Modern");
    assert_eq!(f.text(&profile("broken")), "{ nope");
    assert!(!f.path(&profile("shared")).exists());
    e.restore().unwrap();
    assert_eq!(f.text(&profile("work")), "{\n  \"editor.fontSize\": 15\n}\n");
}

#[test]
fn one_vault_that_cannot_be_used_does_not_stop_the_others() {
    let f = Fake::full();
    std::fs::create_dir_all(f.path("Gone/.obsidian")).unwrap();
    f.put("Gone/.obsidian/appearance.json", "{ broken");
    apply(&f, &["obsidian"], &choice(TEAL, Look::Dark));
    assert!(f.path("Notes/.obsidian/snippets/undertone.css").exists());
    assert_eq!(f.text("Gone/.obsidian/appearance.json"), "{ broken");
    assert!(!f.path("Gone/.obsidian/snippets").exists());
}

#[test]
fn fzf_colors_do_not_pile_up_in_nested_shells() {
    let f = Fake::full();
    apply(&f, &["fzf"], &choice(TEAL, Look::Dark));
    let file = f.path(".config/fzf/undertone.sh");
    let script = "setopt nounset; FZF_DEFAULT_OPTS='--height 40%'; . $1; . $1; print -r -- $FZF_DEFAULT_OPTS; exec zsh -fc '. $1; print -r -- $FZF_DEFAULT_OPTS' x $1";
    let out = std::process::Command::new("/bin/zsh").args(["-fc", script, "x"]).arg(file).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    for line in text.lines() {
        assert!(line.starts_with("--height 40%") && line.matches("--color").count() == 1, "{line}");
    }
}

#[test]
fn settings_saved_by_windows_editors_still_work() {
    for text in
        ["\u{feff}{\n  \"editor.fontSize\": 13\n}\n", "{\r\n  // mine\r\n  \"editor.fontSize\": 13,\r\n}\r\n"]
    {
        let f = Fake::full();
        let file = format!("{SUPPORT}/Code/User/settings.json");
        f.put(&file, text);
        let mut e = apply(&f, &["vscode"], &choice(TEAL, Look::Dark));
        relaxed(f.text(&file).trim_start_matches('\u{feff}'));
        e.undo().unwrap();
        assert_eq!(f.text(&file), text);
    }
}

#[test]
fn printing_and_exporting_keep_plain_paper() {
    let f = Fake::full();
    apply(&f, &["typora", "obsidian"], &choice(TEAL, Look::Dark));
    let typora = f.text(&format!("{SUPPORT}/abnerworks.Typora/themes/base.user.css"));
    assert_eq!(typora.matches("@media screen and (prefers-color-scheme").count(), 2);
    assert!(f.text("Notes/.obsidian/snippets/undertone.css").contains("@media screen {"));
}

#[test]
fn alacritty_keeps_windows_line_endings() {
    let f = Fake::full();
    let file = ".config/alacritty/alacritty.toml";
    let text = "# mine\r\n[general]\r\nimport = [\"a.toml\"]\r\n\r\n[font]\r\nsize = 13.0\r\n";
    f.put(file, text);
    let mut e = apply(&f, &["alacritty"], &choice(TEAL, Look::Dark));
    let now = f.text(file);
    assert_eq!(now.matches('\n').count(), now.matches("\r\n").count());
    e.undo().unwrap();
    assert_eq!(f.text(file), text);
}

#[test]
fn wezterm_is_told_about_new_colors_when_the_settings_are_not_ours() {
    let f = Fake::full();
    let file = f.path(".config/wezterm/wezterm.lua");
    f.put(".config/wezterm/wezterm.lua", "return { color_scheme = 'Undertone' }\n");
    let old = std::time::SystemTime::UNIX_EPOCH;
    std::fs::File::options().append(true).open(&file).unwrap().set_modified(old).unwrap();
    apply(&f, &["wezterm"], &choice(TEAL, Look::Dark));
    assert!(std::fs::metadata(&file).unwrap().modified().unwrap() > old);
    assert_eq!(f.text(".config/wezterm/wezterm.lua"), "return { color_scheme = 'Undertone' }\n");
}
