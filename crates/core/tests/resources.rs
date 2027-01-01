mod fake;
use fake::*;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use undertone_core::*;

/// Writes a value, checks it reads back, puts the old one back, and expects identical bytes.
fn round_trip(f: &Fake, name: &str, r: Resource, value: &str) {
    let path = f.path(name);
    let bytes = fs::read(&path).ok();
    let before = r.read(f).unwrap();
    let second = if matches!(r, Resource::Block { .. }) { "y\n" } else { "\"second\"" };
    for v in [value, second, value] {
        r.write(Some(&v.into()), f).unwrap();
        assert_eq!(r.read(f).unwrap(), Some(v.into()), "{r:?}");
    }
    r.write(before.as_ref(), f).unwrap();
    assert_eq!(fs::read(&path).ok(), bytes, "{r:?}");
}

fn json(f: &Fake, keys: &[&str]) -> Resource {
    Resource::Json { path: f.path("a.json"), keys: keys.iter().map(|k| k.to_string()).collect() }
}

#[test]
fn json_keeps_every_other_byte() {
    let f = Fake::empty();
    for text in [
        "{}",
        "{ }\n",
        "{\"a\":1}",
        "{\n  \"a\": 1,\n  \"b\": [1, {\"c\": \"}\"}], // note, with } and \"\n  /* x */ \"p\": {\"n\": {}, \"m\": \"\\\"\\u00e9\"}\n}\n",
        "{\"p\": {\"m\": {\"k\": 1}, \"z\": 2}, \"a\": null,}",
        "\u{feff}{\"a\": 1.5e3}",
        "{\n\t\"é\": \"ü\",\n\t\"a\": true\n}",
    ] {
        for keys in [&["a"][..], &["new"], &["p", "m"], &["p", "new"], &["x", "y", "z"]] {
            f.put("a.json", text);
            round_trip(&f, "a.json", json(&f, keys), "{\"q\": [1, 2]}");
        }
    }
}

#[test]
fn json_makes_and_removes_a_missing_file() {
    let f = Fake::empty();
    round_trip(&f, "a.json", json(&f, &["theme"]), "\"x\"");
}

#[test]
fn json_result_is_still_valid() {
    let f = Fake::empty();
    f.put("a.json", "{\"a\": 1, \"b\": {\"c\": 2}}");
    json(&f, &["b", "d"]).write(Some(&"{\"e\": 3}".into()), &*f).unwrap();
    let v: serde_json::Value = serde_json::from_str(&f.text("a.json")).unwrap();
    assert_eq!(v, serde_json::json!({"a": 1, "b": {"c": 2, "d": {"e": 3}}}));
}

#[test]
fn broken_json_is_left_alone() {
    let f = Fake::empty();
    for text in
        ["{", "[1]", "{\"a\" 1}", "{\"a\": 1} x", "{\"a\": tru}", "{\"a\": \"", "{\"a\": \"\\", "nope"]
    {
        f.put("a.json", text);
        assert!(json(&f, &["a"]).read(&*f).is_err(), "{text:?}");
        assert!(json(&f, &["a"]).write(Some(&"1".into()), &*f).is_err(), "{text:?}");
        assert_eq!(f.text("a.json"), text);
    }
}

#[test]
fn blocks_leave_the_rest_alone() {
    let f = Fake::empty();
    for comment in [Comment::Hash, Comment::Css] {
        let r = Resource::Block { path: f.path("conf"), comment };
        let _ = fs::remove_file(f.path("conf"));
        round_trip(&f, "conf", r.clone(), "x = 1\n");
        for text in ["", "a", "a\n", "a\n\n\n", "a\r\nb\r\n", "# é\n"] {
            f.put("conf", text);
            r.write(Some(&"x = 1\n".into()), &*f).unwrap();
            r.write(Some(&"y = 2\nz = 3\n".into()), &*f).unwrap();
            assert_eq!(r.read(&*f).unwrap(), Some("y = 2\nz = 3\n".into()));
            assert!(f.text("conf").starts_with(text));
            r.write(None, &*f).unwrap();
            assert_eq!(f.text("conf"), text);
        }
    }
}

#[test]
fn a_block_survives_lines_added_after_it() {
    let f = Fake::empty();
    f.put("conf", "a");
    let r = Resource::Block { path: f.path("conf"), comment: Comment::Hash };
    r.write(Some(&"x\n".into()), &*f).unwrap();
    f.put("conf", &(f.text("conf") + "mine\n"));
    r.write(None, &*f).unwrap();
    assert_eq!(f.text("conf"), "a\nmine\n");
}

#[test]
fn a_half_deleted_block_is_an_error() {
    let f = Fake::empty();
    f.put("conf", "a\n# >>> Undertone\nx\n");
    let r = Resource::Block { path: f.path("conf"), comment: Comment::Hash };
    assert!(r.write(Some(&"y\n".into()), &*f).is_err());
    assert_eq!(f.text("conf"), "a\n# >>> Undertone\nx\n");
}

#[test]
fn ini_keeps_every_other_byte() {
    let f = Fake::empty();
    let r = |key: &str| Resource::Ini { path: f.path("a.ini"), section: "P".into(), key: key.into() };
    for text in ["[P]\n", "[A]\nk=0\n[P]\nk=1\nkk=2\n\n[B]\nk=3\n", "[P]\r\nk=1\r\n"] {
        for key in ["k", "G\\new"] {
            f.put("a.ini", text);
            round_trip(&f, "a.ini", r(key), "/a b/c");
        }
    }
    f.put("a.ini", "[A]\nk=0");
    r("k").write(Some(&"1".into()), &*f).unwrap();
    assert_eq!(f.text("a.ini"), "[A]\nk=0\n[P]\nk=1\n");
    let top = Resource::Ini { path: f.path("a.ini"), section: String::new(), key: "k ".into() };
    for text in ["", "# note\nk = 1\nj = 2\n", "j = 2\n[A]\nk = 0\n"] {
        f.put("a.ini", text);
        round_trip(&f, "a.ini", top.clone(), " \"x\"");
    }
}

#[test]
fn an_empty_json_file_counts_as_missing() {
    let f = Fake::empty();
    f.put("a.json", "\n");
    json(&f, &["a"]).write(Some(&"1".into()), &*f).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&f.text("a.json")).unwrap(),
        serde_json::json!({"a": 1})
    );
}

#[test]
fn toml_keeps_every_other_byte() {
    let f = Fake::empty();
    let r = |keys: &[&str]| Resource::Toml {
        path: f.path("a.toml"),
        keys: keys.iter().map(|k| k.to_string()).collect(),
    };
    for text in [
        "# a\n[g]\nk  =  [ \"x\" ]   # why\nj = 1\n\n[h]\nk = 0x10\n",
        "[g]\nj = 1 # b\n",
        "[h]\nk = 'é'\n",
        "g = { j = 1, k = 2 }\n",
    ] {
        f.put("a.toml", text);
        round_trip(&f, "a.toml", r(&["g", "k"]), "[\"y\", \"z\"]");
    }
    fs::remove_file(f.path("a.toml")).unwrap();
    round_trip(&f, "a.toml", r(&["g", "k"]), "[\"y\"]");
    f.put("a.toml", "g = [");
    assert!(r(&["g", "k"]).write(Some(&"1".into()), &*f).is_err());
    assert_eq!(f.text("a.toml"), "g = [");
}

#[test]
fn links_and_permissions_survive() {
    let f = Fake::empty();
    f.put("dotfiles/conf", "a\n");
    fs::set_permissions(f.path("dotfiles/conf"), fs::Permissions::from_mode(0o600)).unwrap();
    symlink("dotfiles/conf", f.path("conf")).unwrap();
    let r = Resource::Block { path: f.path("conf"), comment: Comment::Hash };
    r.write(Some(&"x\n".into()), &*f).unwrap();
    assert!(fs::symlink_metadata(f.path("conf")).unwrap().is_symlink());
    assert!(f.text("dotfiles/conf").contains("x\n"));
    let mode = fs::metadata(f.path("dotfiles/conf")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(fs::read_dir(f.path("dotfiles")).unwrap().count(), 1, "no temporary files left");
}
