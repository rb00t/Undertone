use super::{Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Map, Value};
use undertone_palette::{Look, Palette, Rgb};

pub struct OpenCode;

const DESKTOP: &str = "ai.opencode.desktop";

/// Nine steps from text-like to background-like, with the color itself at 400.
fn scale(p: &Palette, color: Rgb) -> Value {
    let steps = [
        p.text.mix(color, 0.15),
        p.text.mix(color, 0.6),
        color.mix(p.text, 0.25),
        color,
        color.mix(p.background, 0.45),
        color.mix(p.background, 0.65),
        color.mix(p.background, 0.8),
        color.mix(p.background, 0.9),
        color.mix(p.background, 0.96),
    ];
    let steps: Map<String, Value> =
        steps.iter().enumerate().map(|(i, c)| (format!("{}00", i + 1), c.hex().into())).collect();
    steps.into()
}

/// The desktop app reads `palette` and `overrides`; the terminal version reads `hue`.
/// Each ignores the other's part, so one file serves both.
fn mode(p: &Palette) -> Value {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let neutral = json!({
        "100": p.text.hex(), "200": p.text.mix(p.muted, 0.5).hex(), "300": p.muted.hex(),
        "400": p.muted.mix(p.border, 0.5).hex(), "500": p.border.hex(),
        "600": p.surface.mix(p.border, 0.5).hex(), "700": p.surface.hex(),
        "800": p.surface.mix(p.background, 0.5).hex(), "900": p.background.hex(),
    });
    json!({"hue": {
        "neutral": neutral, "gray": "$hue.neutral",
        "accent": scale(p, p.accent), "interactive": "$hue.accent",
        "red": scale(p, red), "green": scale(p, green), "yellow": scale(p, yellow),
        "orange": scale(p, red.mix(yellow, 0.5)), "blue": scale(p, blue),
        "purple": scale(p, magenta), "cyan": scale(p, cyan),
    },
    "palette": {
        "neutral": p.background.hex(), "ink": p.text.hex(), "primary": p.accent.hex(),
        "accent": p.accent.hex(), "interactive": p.accent.hex(),
        "success": green.hex(), "warning": yellow.hex(), "error": red.hex(), "info": blue.hex(),
        "diffAdd": green.hex(), "diffDelete": red.hex(),
    },
    "overrides": {
        "syntax-comment": p.muted.hex(), "syntax-keyword": magenta.hex(), "syntax-string": green.hex(),
        "syntax-primitive": blue.hex(), "syntax-constant": red.mix(yellow, 0.5).hex(),
    }})
}

fn theme(choice: &Choice) -> Value {
    json!({
        "$schema": "https://opencode.ai/theme.json",
        "id": "undertone",
        "name": "Undertone",
        "base": {
            "categorical": ["blue", "purple", "green", "orange", "red"],
            "text": {
                "base": "$hue.neutral.100",
                "muted": "$hue.neutral.300",
                "action": {
                    "primary": {"base": "$text.base", "$disabled": "$text.muted", "$focused": "$text.base", "$selected": "$hue.interactive.400"},
                    "secondary": {"base": "$text.muted", "$hovered": "$text.base", "$focused": "$hue.interactive.200"},
                    "destructive": {"base": "$hue.neutral.900", "$disabled": "$text.muted"}
                },
                "formfield": {"base": "$text.base", "$hovered": "$hue.interactive.400", "$focused": "$hue.interactive.400", "$pressed": "$hue.interactive.400", "$disabled": "$text.muted", "$selected": "$hue.interactive.400"},
                "feedback": {"error": {"base": "$hue.red.400"}, "warning": {"base": "$hue.yellow.400"}, "success": {"base": "$hue.green.400"}, "info": {"base": "$hue.blue.400"}}
            },
            "background": {
                "base": "$hue.neutral.900",
                "raised": {"base": "$hue.neutral.700", "high": "$hue.neutral.600", "max": "$hue.neutral.500"},
                "action": {
                    "primary": {"base": "transparent", "$hovered": "$hue.neutral.700", "$focused": "$hue.interactive.600", "$selected": "transparent"},
                    "secondary": {"base": "transparent"},
                    "destructive": {"base": "$hue.red.400"}
                },
                "formfield": {"base": "$background.base"},
                "feedback": {"error": {"base": "$background.base"}, "warning": {"base": "$background.base"}, "success": {"base": "$background.base"}, "info": {"base": "$background.base"}}
            },
            "border": {"base": "$hue.neutral.500"},
            "scrollbar": {"base": "$hue.neutral.400"},
            "diff": {
                "text": {"added": "$hue.green.300", "removed": "$hue.red.300", "context": "$hue.neutral.300", "hunkHeader": "$hue.neutral.300"},
                "background": {"added": "$hue.green.700", "removed": "$hue.red.700", "context": "$hue.neutral.700"},
                "highlight": {"added": "$hue.green.300", "removed": "$hue.red.300"},
                "lineNumber": {"text": "$hue.neutral.300", "background": {"added": "$hue.green.800", "removed": "$hue.red.800"}}
            },
            "syntax": {
                "comment": "$hue.neutral.300", "keyword": "$hue.purple.400", "function": "$hue.blue.400",
                "variable": "$hue.neutral.100", "string": "$hue.green.400", "number": "$hue.orange.400",
                "type": "$hue.yellow.400", "operator": "$hue.cyan.400", "punctuation": "$hue.neutral.200"
            },
            "markdown": {
                "text": "$hue.neutral.100", "heading": "$hue.accent.400", "link": "$hue.blue.400",
                "linkText": "$hue.cyan.400", "code": "$hue.green.400", "blockQuote": "$hue.yellow.400",
                "emphasis": "$hue.yellow.400", "strong": "$hue.orange.400", "horizontalRule": "$hue.neutral.400",
                "listItem": "$hue.accent.400", "listEnumeration": "$hue.cyan.400", "image": "$hue.blue.400",
                "imageText": "$hue.cyan.400", "codeBlock": "$hue.neutral.100"
            },
            "@dialog": {"background": {"base": "$background.raised.base", "action": {"primary": {"$hovered": "$background.raised.max"}, "secondary": {"$hovered": "$background.raised.max"}}}},
            "@footer": {"text": {"muted": "$hue.neutral.200"}}
        },
        "light": mode(&choice.light),
        "dark": mode(&choice.dark),
    })
}

impl Adapter for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }
    fn name(&self) -> &'static str {
        "OpenCode"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        // Version 2 keeps terminal settings in cli.json. Version 1 used another theme format.
        let folder = sys.home().join(".config/opencode");
        if folder.join("cli.json").is_file() {
            Some(Target::Ready(if sys.app(DESKTOP).is_some() {
                "Desktop app: choose Undertone in its settings once".into()
            } else {
                "Terminal version".into()
            }))
        } else if folder.is_dir() {
            Some(Target::Unavailable("Needs OpenCode 2, opened once".into()))
        } else {
            None
        }
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = sys.home().join(".config/opencode");
        let text = serde_json::to_string_pretty(&theme(choice)).map_err(|e| e.to_string())? + "\n";
        let mode = match (choice.auto, choice.look) {
            (true, _) => "system",
            (_, Look::Light) => "light",
            (_, Look::Dark) => "dark",
        };
        let setting = json!({"name": "undertone", "mode": mode}).to_string();
        Ok(vec![
            (Resource::File { path: folder.join("themes/undertone.json") }, text.into()),
            (Resource::Json { path: folder.join("cli.json"), keys: vec!["theme".into()] }, setting.into()),
        ])
    }
    fn after(&self, _: &dyn System, _: bool) -> String {
        "Shows the next time OpenCode starts".into()
    }
}
