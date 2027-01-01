use super::{support, Adapter, Choice, Target};
use crate::resource::Resource;
use crate::system::{Result, System};
use serde_json::{json, Value};
use std::path::PathBuf;
use undertone_palette::Palette;

pub struct QBittorrent;

const BUNDLE: &str = "org.qbittorrent.qBittorrent";

fn config(sys: &dyn System) -> PathBuf {
    sys.home().join(".config/qBittorrent/qBittorrent.ini")
}

fn colors(p: &Palette) -> Value {
    let faint = p.muted.mix(p.background, 0.35).hex();
    let button = p.surface.mix(p.border, 0.4).hex();
    let mut out = json!({
        "Palette.Window": p.surface.hex(), "Palette.WindowText": p.text.hex(),
        "Palette.Base": p.background.hex(), "Palette.AlternateBase": p.background.mix(p.surface, 0.6).hex(),
        "Palette.Text": p.text.hex(), "Palette.ToolTipBase": p.surface.hex(), "Palette.ToolTipText": p.text.hex(),
        "Palette.BrightText": p.error.hex(), "Palette.Highlight": p.accent.hex(),
        "Palette.HighlightedText": p.on_accent.hex(), "Palette.Button": button, "Palette.ButtonText": p.text.hex(),
        "Palette.Link": p.info.hex(), "Palette.LinkVisited": p.ansi[5].hex(), "Palette.Mid": p.border.hex(),
        "Palette.WindowTextDisabled": faint, "Palette.TextDisabled": faint, "Palette.ButtonTextDisabled": faint,
        "Log.TimeStamp": p.muted.hex(), "Log.Normal": p.text.hex(), "Log.Info": p.info.hex(),
        "Log.Warning": p.warning.hex(), "Log.Critical": p.error.hex(), "Log.BannedPeer": p.error.hex(),
        "RSS.ReadArticle": p.muted.hex(), "RSS.UnreadArticle": p.accent.hex(),
    });
    for (names, color) in [
        (
            &["Downloading", "ForcedDownloading", "DownloadingMetadata", "ForcedDownloadingMetadata"][..],
            p.success,
        ),
        (&["Uploading", "ForcedUploading"], p.info),
        (&["StalledDownloading", "StalledUploading", "QueuedDownloading", "QueuedUploading"], p.muted),
        (&["StoppedDownloading", "StoppedUploading"], p.muted),
        (&["CheckingDownloading", "CheckingUploading", "CheckingResumeData", "Moving"], p.warning),
        (&["MissingFiles", "Error"], p.error),
    ] {
        for name in names {
            out[format!("TransferList.{name}")] = color.hex().into();
        }
    }
    out
}

impl Adapter for QBittorrent {
    fn id(&self) -> &'static str {
        "qbittorrent"
    }
    fn name(&self) -> &'static str {
        "qBittorrent"
    }
    fn bundle(&self) -> Option<&'static str> {
        Some(BUNDLE)
    }
    fn needs_quit(&self) -> bool {
        true
    }
    fn detect(&self, sys: &dyn System) -> Option<Target> {
        sys.app(BUNDLE)?;
        Some(if config(sys).is_file() {
            Target::Ready("Full palette".into())
        } else {
            Target::Unavailable("Open qBittorrent once first".into())
        })
    }
    fn edits(&self, sys: &dyn System, choice: &Choice) -> Result<Vec<(Resource, Value)>> {
        let theme = support(sys).join("qbittorrent/config.json");
        let text = json!({
            "colors": colors(choice.palette()),
            "colors.light": colors(if choice.auto { &choice.light } else { choice.palette() }),
            "colors.dark": colors(if choice.auto { &choice.dark } else { choice.palette() }),
        });
        let text = serde_json::to_string_pretty(&text).map_err(|e| e.to_string())? + "\n";
        let key =
            |key: &str| Resource::Ini { path: config(sys), section: "Preferences".into(), key: key.into() };
        Ok(vec![
            (Resource::File { path: theme.clone() }, text.into()),
            (key("General\\CustomUIThemePath"), theme.to_string_lossy().into()),
            (key("General\\UseCustomUITheme"), "true".into()),
        ])
    }
}
