use super::{Adapter, Choice, Target};
use crate::resource::{plist_text, Comment, Resource};
use crate::system::{Result, System};
use serde_json::Value;
use undertone_palette::{Palette, Rgb};

pub struct Bat;

fn dict(items: Vec<(&str, plist::Value)>) -> plist::Value {
    items.into_iter().map(|(k, v)| (k.to_string(), v)).collect::<plist::Dictionary>().into()
}

fn theme(p: &Palette) -> Result<String> {
    let [_, red, green, yellow, blue, magenta, cyan, ..] = p.ansi;
    let text = |c: Rgb| plist::Value::from(c.hex());
    let mut rules = vec![dict(vec![(
        "settings",
        dict(vec![
            ("background", text(p.background)),
            ("foreground", text(p.text)),
            ("caret", text(p.accent)),
            ("lineHighlight", text(p.surface)),
            ("selection", text(p.selection)),
            ("gutterForeground", text(p.muted)),
        ]),
    )])];
    for (scope, color) in [
        ("comment, punctuation.definition.comment", p.muted),
        ("string", green),
        ("constant.numeric, constant.language, constant.character", yellow),
        ("keyword, storage", magenta),
        ("keyword.operator", p.text),
        ("entity.name.function, support.function, variable.function", blue),
        ("entity.name.class, entity.name.type, entity.name.struct, support.type, support.class", cyan),
        ("entity.name.tag, variable.language, constant.character.escape", red),
        ("entity.other.attribute-name, support.type.property-name", blue),
        ("markup.heading, entity.name.section", p.accent),
        ("markup.inserted", p.success),
        ("markup.deleted, invalid", p.error),
    ] {
        rules
            .push(dict(vec![("scope", scope.into()), ("settings", dict(vec![("foreground", text(color))]))]));
    }
    plist_text(&dict(vec![("name", "Undertone".into()), ("settings", plist::Value::Array(rules))]))
}

impl Adapter for Bat {
    fn id(&self) -> &'static str {
        "bat"
    }
    fn name(&self) -> &'static str {
        "bat"
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.tool("bat")?;
        Some(Target::Ready("Code colors".into()))
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let folder = sys.home().join(".config/bat");
        Ok(vec![
            (
                Resource::File { path: folder.join("themes/Undertone.tmTheme") },
                theme(choice.palette())?.into(),
            ),
            (
                Resource::Block { path: folder.join("config"), comment: Comment::Hash },
                "--theme=\"Undertone\"\n".into(),
            ),
        ])
    }
    fn after(&self, sys: &dyn System, _: bool) -> String {
        let built = sys.tool("bat").is_some_and(|bat| sys.run(&bat, &["cache", "--build"]).is_ok());
        if built {
            String::new()
        } else {
            "Run \"bat cache --build\" to see it".into()
        }
    }
}
