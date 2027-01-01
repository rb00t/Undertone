use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::Value;
use undertone_palette::Palette;

pub struct Btop;

fn theme(p: &Palette) -> String {
    let mut out = String::from("# Written by Undertone. Changes here are replaced.\n");
    let mut set = |name: &str, color: undertone_palette::Rgb| {
        out += &format!("theme[{name}]=\"{color}\"\n");
    };
    for (name, color) in [
        ("main_bg", p.background),
        ("main_fg", p.text),
        ("title", p.text),
        ("hi_fg", p.accent),
        ("selected_bg", p.selection),
        ("selected_fg", p.text),
        ("inactive_fg", p.muted),
        ("graph_text", p.muted),
        ("meter_bg", p.border),
        ("proc_misc", p.accent),
        ("cpu_box", p.accent),
        ("mem_box", p.success),
        ("net_box", p.info),
        ("proc_box", p.border),
        ("div_line", p.border),
    ] {
        set(name, color);
    }
    let hot = [p.success, p.warning, p.error];
    let calm = [p.accent.mix(p.background, 0.4), p.accent.mix(p.background, 0.2), p.accent];
    for (name, colors) in [
        ("temp", hot),
        ("cpu", hot),
        ("used", hot),
        ("free", calm),
        ("cached", calm),
        ("available", calm),
        ("download", calm),
        ("upload", calm),
        ("process", hot),
    ] {
        for (part, color) in ["start", "mid", "end"].iter().zip(colors) {
            set(&format!("{name}_{part}"), color);
        }
    }
    out
}

impl Adapter for Btop {
    fn id(&self) -> &'static str {
        "btop"
    }
    fn name(&self) -> &'static str {
        "btop"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.tool("btop")?;
        Some(if sys.home().join(".config/btop/btop.conf").is_file() {
            Target::Ready("Full palette".into())
        } else {
            Target::Unavailable("Open btop once first".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = sys.home().join(".config/btop");
        // btop writes its settings as `name = value`, with a space on both sides.
        let setting = Resource::Ini {
            path: folder.join("btop.conf"),
            section: String::new(),
            key: "color_theme ".into(),
        };
        Ok(vec![
            (Resource::File { path: folder.join("themes/undertone.theme") }, theme(choice.palette()).into()),
            (setting, " \"undertone\"".into()),
        ])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        // btop saves its own settings when it closes.
        if sys.run("/usr/bin/pgrep".as_ref(), &["-x", "btop"]).is_ok() {
            "Close btop first, then do this again".into()
        } else {
            String::new()
        }
    }
}
