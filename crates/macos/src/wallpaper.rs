//! Finds and reads the wallpaper of each display.
use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSWorkspace};
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CGPoint, CGRect, CGSize, CFURL, CFUUID,
};
use objc2_core_graphics::*;
use objc2_foundation::{NSNumber, NSString};
use objc2_image_io::*;
use std::fs::Permissions;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::time::SystemTime;
use undertone_core::Result;
use undertone_palette::Rgb;

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: u32,
    pub name: String,
    pub wallpaper: Wall,
    /// When the picture file last changed. Some apps put a new picture in the same file.
    pub changed: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wall {
    File(PathBuf),
    Color(Rgb),
    /// macOS doesn't share what it looks like.
    Hidden,
}

impl Display {
    pub fn file(&self) -> Option<&PathBuf> {
        match &self.wallpaper {
            Wall::File(path) => Some(path),
            _ => None,
        }
    }
}

/// An sRGB picture, four bytes per pixel, no transparency.
#[derive(Clone)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgbx: Vec<u8>,
}

impl Picture {
    pub fn pixels(&self) -> Vec<Rgb> {
        self.rgbx.as_chunks().0.iter().map(|&[r, g, b, _]| Rgb(r, g, b)).collect()
    }
}

/// Every display, the main one first.
pub fn displays(mtm: MainThreadMarker) -> Vec<Display> {
    let store =
        std::env::home_dir().unwrap_or_default().join("Library/Application Support/com.apple.wallpaper");
    let workspace = NSWorkspace::sharedWorkspace();
    NSScreen::screens(mtm)
        .iter()
        .filter_map(|screen| {
            let id = screen.deviceDescription().objectForKey(&NSString::from_str("NSScreenNumber"))?;
            let id = id.downcast::<NSNumber>().ok()?.as_u32();
            let url = workspace.desktopImageURLForScreen(&screen).and_then(|url| url.path());
            let wallpaper = wall(&store, &uuid(id), url.map(|p| PathBuf::from(p.to_string())));
            Some(Display {
                id,
                name: screen.localizedName().to_string(),
                changed: changed(&wallpaper),
                wallpaper,
            })
        })
        .collect()
}

/// Asked every few seconds on the main thread, so it leaves out other drives, which can be slow
/// to answer, and other apps' private folders.
fn changed(wallpaper: &Wall) -> Option<SystemTime> {
    let Wall::File(path) = wallpaper else { return None };
    if path.starts_with("/Volumes") || private(path) {
        return None;
    }
    std::fs::metadata(path).ok()?.modified().ok()
}

fn private(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "Containers" || c.as_os_str() == "Group Containers")
}

#[link(name = "ColorSync", kind = "framework")]
extern "C" {
    fn CGDisplayCreateUUIDFromDisplayID(display: u32) -> *const CFUUID;
}

/// The name macOS files a display's settings under.
fn uuid(display: u32) -> String {
    let id = NonNull::new(unsafe { CGDisplayCreateUUIDFromDisplayID(display) }.cast_mut());
    let id = id.map(|id| unsafe { CFRetained::from_raw(id) });
    id.and_then(|id| CFUUID::new_string(None, Some(&id))).map(|s| s.to_string()).unwrap_or_default()
}

/// Reads a picture file, scaled so its longer side is at most `size`.
pub fn read(path: &Path, size: i32) -> Result<Picture> {
    if let Err(e) = std::fs::File::open(path) {
        return Err(match e.kind() {
            std::io::ErrorKind::NotFound => format!("{} doesn't exist", path.display()),
            _ => format!("macOS doesn't let Undertone open {}", path.display()),
        });
    }
    let unreadable = || "That file isn't a picture Undertone can read".to_string();
    unsafe {
        let url = CFURL::from_file_path(path).ok_or_else(unreadable)?;
        let source = CGImageSource::with_url(&url, None).ok_or_else(unreadable)?;
        let size = CFNumber::new_i32(size);
        let yes = CFBoolean::new(true);
        let options = CFDictionary::<CFString, objc2_core_foundation::CFType>::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
            ],
            &[yes.as_ref(), yes.as_ref(), size.as_ref()],
        );
        let image = source.thumbnail_at_index(0, Some(options.as_opaque())).ok_or_else(unreadable)?;
        flatten(&image)
    }
}

/// What the person sees when macOS won't share a wallpaper file.
pub const PRIVATE: &str = "Another app keeps this wallpaper private";

/// Reads a display's wallpaper. A file inside another app's private folder makes macOS ask the
/// person first, so call this off the main thread. `kept` is where Undertone keeps its own copy
/// of such a file, so the question doesn't come back until the wallpaper changes.
pub fn current(display: &Display, size: i32, kept: &Path) -> Result<Picture> {
    let path = match &display.wallpaper {
        Wall::File(path) => path,
        Wall::Color(Rgb(r, g, b)) => {
            let (width, height) = (160, 100);
            return Ok(Picture { width, height, rgbx: [*r, *g, *b, 255].repeat(width * height) });
        }
        Wall::Hidden => return Err("macOS doesn't share what this wallpaper looks like".into()),
    };
    if path.is_dir() {
        return Err("This wallpaper changes between the pictures in a folder".into());
    }
    if !private(path) {
        std::fs::File::open(path).map_err(|e| why(&e))?;
        return read(path, size);
    }
    let copy = kept.join(key(path));
    if let Ok(picture) = read(&copy, size) {
        return Ok(picture);
    }
    let bytes = std::fs::read(path).map_err(|e| why(&e))?;
    // Without the copy macOS only asks again next time, so a failure here is fine.
    if keep(kept, &copy, &bytes).is_ok() {
        return read(&copy, size);
    }
    read(path, size)
}

/// A name that changes when the wallpaper does.
fn key(path: &Path) -> String {
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    std::fs::metadata(path).and_then(|m| m.modified()).ok().hash(&mut hash);
    format!("{:016x}", hash.finish())
}

/// Saves a copy only this person can read, and drops all but the newest few.
fn keep(folder: &Path, copy: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    std::fs::set_permissions(folder, Permissions::from_mode(0o700))?;
    std::fs::write(copy, bytes)?;
    std::fs::set_permissions(copy, Permissions::from_mode(0o600))?;
    let mut old: Vec<_> = std::fs::read_dir(folder)?
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort_by(|a, b| b.cmp(a));
    for (_, path) in old.into_iter().skip(4) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

fn why(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "The wallpaper file has moved",
        _ => PRIVATE,
    }
    .into()
}

/// What is on a display. `path` is what macOS answers when asked directly. For anything that isn't
/// a picture file it answers with its default wallpaper, so then its own settings in `store` decide.
fn wall(store: &Path, display: &str, path: Option<PathBuf>) -> Wall {
    let real = path.as_ref().is_some_and(|p| !p.ends_with("CoreServices/DefaultDesktop.heic"));
    if !real {
        if let Some(wall) = stored(store, display) {
            return wall;
        }
    }
    let Some(path) = path else { return Wall::Hidden };
    // Apple's wallpapers aren't on the Mac until they are downloaded, but a small copy always is.
    if !path.exists() && path.parent().is_some_and(|p| p.ends_with("com.apple.mobileAssetDesktop")) {
        let small = Path::new("/System/Library/Desktop Pictures/.thumbnails")
            .join(path.file_name().unwrap_or_default());
        if small.exists() {
            return Wall::File(small);
        }
    }
    Wall::File(path)
}

/// Pictures macOS ships of the wallpapers it draws itself.
const DRAWN: [(&str, &str); 6] = [
    ("com.apple.wallpaper.choice.macintosh", "Wallpapers/.thumbnails/Macintosh.heic"),
    ("com.apple.wallpaper.choice.sonoma", "Desktop Pictures/.thumbnails/Sonoma.heic"),
    ("com.apple.wallpaper.choice.ventura", "Desktop Pictures/.thumbnails/Ventura Graphic.heic"),
    ("com.apple.wallpaper.choice.monterey", "Desktop Pictures/.thumbnails/Monterey Graphic.heic"),
    (
        "com.apple.wallpaper.choice.sequoia",
        "ExtensionKit/Extensions/WallpaperSequoiaExtension.appex/Contents/Resources/thumbnail.heic",
    ),
    (
        "com.apple.NeptuneOneExtension",
        "ExtensionKit/Extensions/NeptuneOneWallpaper.appex/Contents/Resources/thumbnail.heic",
    ),
];

/// The colors macOS offers as wallpapers, by the names in its settings.
const COLORS: [(&str, Rgb); 19] = [
    ("black", Rgb(0, 0, 0)),
    ("blueviolet", Rgb(124, 125, 189)),
    ("cyan", Rgb(0, 187, 217)),
    ("dustyrose", Rgb(231, 132, 139)),
    ("electricblue", Rgb(80, 109, 220)),
    ("gold", Rgb(253, 226, 212)),
    ("gold2", Rgb(247, 227, 211)),
    ("ocher", Rgb(220, 180, 106)),
    ("plum", Rgb(216, 101, 163)),
    ("redorange", Rgb(240, 84, 43)),
    ("rosegold", Rgb(249, 219, 215)),
    ("silver", Rgb(232, 233, 234)),
    ("softpink", Rgb(253, 228, 234)),
    ("spacegray", Rgb(140, 141, 146)),
    ("spacegraypro", Rgb(201, 202, 207)),
    ("stone", Rgb(104, 104, 104)),
    ("teal", Rgb(0, 137, 134)),
    ("turquoisegreen", Rgb(122, 204, 177)),
    ("yellow", Rgb(255, 195, 20)),
];

/// Reads macOS's own `com.apple.wallpaper` folder. `None` means it says nothing useful.
fn stored(store: &Path, display: &str) -> Option<Wall> {
    let index = plist::Value::from_file(store.join("Store/Index.plist")).ok()?;
    let index = index.as_dictionary()?;
    let own = index.get("Displays").and_then(|d| d.as_dictionary()?.get(display));
    let place = own.or(index.get("AllSpacesAndDisplays"))?.as_dictionary()?;
    // "Linked" means the wallpaper and the screen saver are the same.
    let content =
        place.get("Desktop").or(place.get("Linked"))?.as_dictionary()?.get("Content")?.as_dictionary()?;
    let choice = content.get("Choices")?.as_array()?.first()?.as_dictionary()?;
    let provider = choice.get("Provider")?.as_string()?;
    let inner = |data: Option<&plist::Value>| {
        plist::Value::from_reader(Cursor::new(data?.as_data()?)).ok()?.into_dictionary()
    };
    let config = inner(choice.get("Configuration")).unwrap_or_default();
    if let Some((_, picture)) = DRAWN.iter().find(|(name, _)| *name == provider) {
        let path = Path::new("/System/Library").join(picture);
        return Some(if path.exists() { Wall::File(path) } else { Wall::Hidden });
    }
    match provider {
        // Moving wallpapers: macOS keeps a still picture of each video.
        "com.apple.wallpaper.choice.aerials" => {
            let Some(id) = config.get("assetID").and_then(|id| id.as_string()) else {
                return Some(Wall::Hidden);
            };
            let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            let path = store.join(format!("aerials/thumbnails/{id}.png"));
            Some(if plain && path.is_file() { Wall::File(path) } else { Wall::Hidden })
        }
        "com.apple.wallpaper.choice.color" => {
            let named = config.get("systemColor").and_then(|c| c.as_dictionary()?.keys().next());
            let color = match named {
                Some(name) => {
                    let name = name.to_lowercase();
                    COLORS.iter().find(|(n, _)| *n == name).map(|(_, color)| *color)
                }
                None => inner(content.get("EncodedOptionValues")).as_ref().and_then(custom_color),
            };
            Some(color.map_or(Wall::Hidden, Wall::Color))
        }
        "com.apple.wallpaper.choice.image" | "com.apple.wallpaper.choice.dynamic" => None,
        other if other.ends_with("default") => None,
        _ => Some(Wall::Hidden),
    }
}

fn custom_color(options: &plist::Dictionary) -> Option<Rgb> {
    let mut at = options;
    for key in ["values", "customColor", "color", "_0", "color"] {
        at = at.get(key)?.as_dictionary()?;
    }
    let parts: Vec<u8> = at
        .get("components")?
        .as_array()?
        .iter()
        .filter_map(|v| v.as_real().or(v.as_signed_integer().map(|n| n as f64)))
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    match parts[..] {
        // Grays come as one number and an opacity.
        [gray] | [gray, _] => Some(Rgb(gray, gray, gray)),
        [r, g, b, ..] => Some(Rgb(r, g, b)),
        [] => None,
    }
}

fn flatten(image: &CGImage) -> Result<Picture> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let mut rgbx = vec![0u8; width * height * 4];
    unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).ok_or("sRGB is missing")?;
        let context = CGBitmapContextCreate(
            rgbx.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            CGImageAlphaInfo::NoneSkipLast.0,
        )
        .ok_or("There isn't enough memory for the picture")?;
        let area = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width as f64, height as f64));
        CGContext::draw_image(Some(&context), area, Some(image));
    }
    Ok(Picture { width, height, rgbx })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: &str = "/System/Library/Desktop Pictures/Solid Colors/Teal.png";

    fn display(path: PathBuf) -> Display {
        Display { id: 1, name: String::new(), wallpaper: Wall::File(path), changed: None }
    }

    #[test]
    fn a_locked_wallpaper_is_kept_until_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (wall, kept) = (dir.path().join("Containers/app/a.png"), dir.path().join("kept"));
        std::fs::create_dir_all(wall.parent().unwrap()).unwrap();
        std::fs::write(&wall, std::fs::read(GREEN).unwrap()).unwrap();
        let first = current(&display(wall.clone()), 50, &kept).unwrap();
        std::fs::set_permissions(&wall, Permissions::from_mode(0o0)).unwrap();
        assert_eq!(current(&display(wall), 50, &kept).unwrap().rgbx, first.rgbx);
        let other = dir.path().join("Containers/app/b.png");
        std::fs::write(&other, "x").unwrap();
        std::fs::set_permissions(&other, Permissions::from_mode(0o0)).unwrap();
        assert_eq!(current(&display(other), 50, &kept).err().as_deref(), Some(PRIVATE));
        let copy = std::fs::read_dir(&kept).unwrap().next().unwrap().unwrap();
        assert_eq!(copy.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_new_picture_in_the_same_file_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let wall = Wall::File(dir.path().join("a.png"));
        assert_eq!(changed(&wall), None);
        let file = std::fs::File::create(dir.path().join("a.png")).unwrap();
        let first = changed(&wall);
        file.set_modified(SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        assert!(first.is_some() && changed(&wall) != first);
        assert_eq!(changed(&Wall::File("/Volumes/x/a.png".into())), None);
    }

    #[test]
    fn ordinary_wallpapers_are_not_copied() {
        let dir = tempfile::tempdir().unwrap();
        current(&display(GREEN.into()), 50, &dir.path().join("kept")).unwrap();
        assert!(!dir.path().join("kept").exists());
    }

    #[test]
    fn only_a_few_copies_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..9 {
            keep(dir.path(), &dir.path().join(i.to_string()), b"x").unwrap();
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 4);
        assert!(dir.path().join("8").exists());
    }

    /// Writes a wallpaper setting the way macOS does.
    fn setting(store: &Path, place: &str, provider: &str, asset: &str) {
        let mut config = Vec::new();
        plist::to_writer_binary(&mut config, &std::collections::BTreeMap::from([("assetID", asset)]))
            .unwrap();
        let dict =
            |key: &str, value: plist::Value| plist::Value::from(plist::Dictionary::from_iter([(key, value)]));
        let choice = plist::Dictionary::from_iter([
            ("Provider", plist::Value::from(provider)),
            ("Configuration", plist::Value::Data(config)),
        ]);
        let choices = dict("Choices", plist::Value::Array(vec![choice.into()]));
        let index = dict("AllSpacesAndDisplays", dict(place, dict("Content", choices)));
        std::fs::create_dir_all(store.join("Store")).unwrap();
        index.to_file_binary(store.join("Store/Index.plist")).unwrap();
    }

    #[test]
    fn moving_wallpapers_use_their_still() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path();
        assert_eq!(stored(store, ""), None);
        let picture = store.join("aerials/thumbnails/A-1.png");
        std::fs::create_dir_all(picture.parent().unwrap()).unwrap();
        std::fs::write(&picture, "x").unwrap();
        let aerials = "com.apple.wallpaper.choice.aerials";
        for place in ["Desktop", "Linked"] {
            setting(store, place, aerials, "A-1");
            assert_eq!(stored(store, "any"), Some(Wall::File(picture.clone())));
        }
        setting(store, "Desktop", aerials, "missing");
        assert_eq!(stored(store, ""), Some(Wall::Hidden));
        setting(store, "Desktop", "com.apple.wallpaper.choice.image", "A-1");
        assert_eq!(stored(store, ""), None);
    }

    #[test]
    fn drawn_wallpapers_never_pass_for_the_default_one() {
        let dir = tempfile::tempdir().unwrap();
        let default = || Some(PathBuf::from("/System/Library/CoreServices/DefaultDesktop.heic"));
        for (provider, _) in DRAWN {
            setting(dir.path(), "Desktop", provider, "");
            let wall = wall(dir.path(), "", default());
            assert!(matches!(&wall, Wall::File(p) if !p.ends_with("DefaultDesktop.heic")), "{wall:?}");
        }
        setting(dir.path(), "Desktop", "com.example.live", "");
        assert_eq!(wall(dir.path(), "", default()), Wall::Hidden);
        // A real picture wins over what the settings say about another Space.
        assert_eq!(wall(dir.path(), "", Some(GREEN.into())), Wall::File(GREEN.into()));
    }

    #[test]
    fn colors_come_from_the_settings() {
        let value = |text: &str| {
            let xml = format!("<plist version=\"1.0\">{text}</plist>");
            plist::Value::from_reader(Cursor::new(xml)).unwrap()
        };
        let options = value(
            "<dict><key>values</key><dict><key>customColor</key><dict><key>color</key><dict><key>_0</key><dict><key>color</key><dict><key>components</key><array><real>1</real><real>0.5</real><real>0</real><real>1</real></array></dict></dict></dict></dict></dict></dict>",
        );
        assert_eq!(custom_color(options.as_dictionary().unwrap()), Some(Rgb(255, 128, 0)));
        let shown =
            Display { id: 1, name: String::new(), wallpaper: Wall::Color(Rgb(1, 2, 3)), changed: None };
        assert_eq!(current(&shown, 50, Path::new("/none")).unwrap().pixels()[7], Rgb(1, 2, 3));
    }
}
