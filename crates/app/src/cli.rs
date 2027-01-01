//! The same engine from the command line.
use crate::worker::with_closed;
use objc2::MainThreadMarker;
use std::path::Path;
use std::sync::Arc;
use undertone_core::*;
use undertone_macos::wallpaper;
use undertone_palette::*;

const HELP: &str = "Themes your Mac from its wallpaper.

  undertone                      open the app
  undertone list                 show what can be themed on this Mac
  undertone palettes             show the palettes for the wallpaper
  undertone apply <palette>      faithful, muted, vivid, mono or contrast
      --look light|dark|auto     default: auto, which keeps the current look
      --only ghostty,accent      theme only these
      --image <file>             use this picture instead of the wallpaper
  undertone undo                 go back one palette
  undertone restore              put everything back as it was

  --reopen                       with apply, undo or restore: close open apps that
                                 need it, and open them again afterwards";

fn flag<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => args.get(i + 1).map(|v| Some(v.as_str())).ok_or(format!("{name} needs a value")),
    }
}

/// Refuses anything it doesn't know. A typing mistake must not turn into a change to the whole Mac.
/// Returns the word that isn't a flag, such as the palette's name.
fn check(args: &[String]) -> Result<Option<&str>> {
    let (flags, words): (&[&str], usize) = match args[0].as_str() {
        "palettes" => (&["--image"], 0),
        "apply" => (&["--look", "--only", "--image", "--reopen"], 1),
        "undo" | "restore" => (&["--reopen"], 0),
        "list" => (&[], 0),
        _ => return Ok(None),
    };
    let mut rest = args[1..].iter();
    let mut word = None;
    while let Some(a) = rest.next() {
        if flags.contains(&a.as_str()) {
            if a != "--reopen" {
                rest.next();
            }
        } else if a.starts_with('-') || word.is_some() || words == 0 {
            return Err(format!("{} doesn't take {a}. See `undertone help`.", args[0]));
        } else {
            word = Some(a.as_str());
        }
    }
    Ok(word)
}

fn to_close(args: &[String], engine: &Engine, ids: &[&str]) -> Vec<OpenApp> {
    if !args.iter().any(|a| a == "--reopen") {
        return Vec::new();
    }
    engine.items().iter().filter(|i| ids.contains(&i.id)).filter_map(|i| i.open).collect()
}

fn colors(args: &[String]) -> Result<WallpaperColors> {
    let picture = match flag(args, "--image")? {
        Some(file) => wallpaper::read(Path::new(file), 400)?,
        None => {
            let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
            let display = wallpaper::displays(mtm).into_iter().next().ok_or("no display was found")?;
            wallpaper::current(&display, 400, &crate::kept())?
        }
    };
    analyze(&picture.pixels()).ok_or_else(|| "that picture is empty".into())
}

fn show(reports: &[Report]) -> Result<()> {
    if reports.is_empty() {
        println!("Nothing to change.");
    }
    for r in reports {
        let mark = match r.outcome {
            Outcome::Done => "done",
            Outcome::NeedsYou => "waiting",
            Outcome::KeptYours => "kept",
            Outcome::Failed => "failed",
        };
        println!("{mark:8} {:16} {}", r.name, r.note);
    }
    if reports.iter().any(|r| r.outcome == Outcome::Failed) {
        return Err("some items failed".into());
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<()> {
    let open = || Engine::open(Arc::new(crate::mac()?));
    if args[1..].iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let word = check(args)?;
    match args[0].as_str() {
        "list" => {
            for i in open()?.items() {
                println!("{:12} {:16} {}", i.id, i.name, i.note);
            }
            Ok(())
        }
        "palettes" => {
            let w = colors(args)?;
            for style in Style::ALL {
                for look in [Look::Light, Look::Dark] {
                    let p = generate(&w, style, look);
                    println!("{:9} {look:?}\t{} {} {}", style.name(), p.background, p.text, p.accent);
                }
            }
            Ok(())
        }
        "apply" => {
            let name = word.unwrap_or_default().to_lowercase();
            let style = Style::ALL
                .into_iter()
                .find(|s| s.name().to_lowercase() == name)
                .ok_or("name a palette: faithful, muted, vivid, mono or contrast")?;
            let (look, auto) = match flag(args, "--look")?.unwrap_or("auto") {
                "light" => (Look::Light, false),
                "dark" => (Look::Dark, false),
                "auto" => (if crate::mac()?.is_dark() { Look::Dark } else { Look::Light }, true),
                other => return Err(format!("{other} isn't a look: use light, dark or auto")),
            };
            let w = colors(args)?;
            let mut engine = open()?;
            let items = engine.items();
            let ids: Vec<&str> = match flag(args, "--only")? {
                Some(list) => list
                    .split(',')
                    .map(|id| {
                        let known = items.iter().find(|i| i.id == id).map(|i| i.id);
                        known.ok_or(format!("{id} isn't in `undertone list`"))
                    })
                    .collect::<Result<_>>()?,
                None => items.iter().filter(|i| i.ready).map(|i| i.id).collect(),
            };
            let choice = Choice {
                light: generate(&w, style, Look::Light),
                dark: generate(&w, style, Look::Dark),
                look,
                auto,
            };
            let reopen = args.iter().any(|a| a == "--reopen");
            let open = if reopen { engine.to_close(&choice, &ids) } else { Vec::new() };
            show(&with_closed(&open, || engine.apply(&choice, &ids))?)
        }
        "undo" => {
            let mut engine = open()?;
            let ids = engine.undo_ids();
            let open = to_close(args, &engine, &ids.iter().map(String::as_str).collect::<Vec<_>>());
            show(&with_closed(&open, || engine.undo())?)
        }
        "restore" => {
            let mut engine = open()?;
            let ids = engine.restore_ids();
            let open = to_close(args, &engine, &ids.iter().map(String::as_str).collect::<Vec<_>>());
            show(&with_closed(&open, || engine.restore())?)
        }
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(())
        }
        "--version" => {
            println!("undertone {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => Err(format!("unknown command {other}\n\n{HELP}")),
    }
}

#[cfg(test)]
mod tests {
    use super::check;

    fn args(line: &str) -> Vec<String> {
        line.split(' ').map(String::from).collect()
    }

    fn ok(line: &str) -> bool {
        check(&args(line)).is_ok()
    }

    #[test]
    fn typing_mistakes_are_refused() {
        assert_eq!(check(&args("apply --look dark vivid --reopen")), Ok(Some("vivid")));
        for line in
            ["apply vivid", "apply --look dark vivid --only accent,tmux --reopen", "undo --reopen", "list"]
        {
            assert!(ok(line), "{line}");
        }
        for line in [
            "apply vivid --onyl tmux",
            "apply vivid --only=tmux",
            "apply vivid mono",
            "undo now",
            "restore --dry-run",
            "list -a",
        ] {
            assert!(!ok(line), "{line}");
        }
    }
}
