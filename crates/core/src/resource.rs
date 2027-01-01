//! One thing Undertone can change, and how to read it and put it back.
use crate::jsonspan;
use crate::system::{MacSetting, Result, System};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Comment {
    /// `# text`
    Hash,
    /// `/* text */`
    Css,
}

/// Values are JSON. `None` means the thing doesn't exist.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Resource {
    /// A whole file that belongs to Undertone. Value: its text.
    File {
        path: PathBuf,
    },
    /// Marked lines at the end of someone else's file. Value: the lines.
    Block {
        path: PathBuf,
        comment: Comment,
    },
    /// One value inside a JSON file. Value: its raw JSON text.
    Json {
        path: PathBuf,
        keys: Vec<String>,
    },
    /// One value inside a TOML file. Value: its raw TOML text. Undo can leave an empty section
    /// behind when the file only had parts of it, which apps ignore.
    Toml {
        path: PathBuf,
        keys: Vec<String>,
    },
    /// One key in an INI file. Without a section, it's above the first one. Value: the raw text after `=`.
    Ini {
        path: PathBuf,
        section: String,
        key: String,
    },
    /// One preference, or one entry inside a dictionary preference. Value: XML property list text.
    Pref {
        domain: String,
        key: String,
        entry: Option<String>,
    },
    Mac {
        setting: MacSetting,
    },
}

impl Resource {
    pub(crate) fn id(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Whether two values mean the same, however the owning app spelled them.
    pub(crate) fn same(&self, a: &Option<Value>, b: &Option<Value>) -> bool {
        if a == b {
            return true;
        }
        let (Some(Value::String(a)), Some(Value::String(b))) = (a, b) else { return false };
        match self {
            Resource::Json { .. } => {
                matches!((serde_json::from_str::<Value>(a), serde_json::from_str::<Value>(b)), (Ok(a), Ok(b)) if a == b)
            }
            Resource::Pref { .. } => matches!((plist_value(a), plist_value(b)), (Ok(a), Ok(b)) if a == b),
            _ => false,
        }
    }

    pub fn read(&self, sys: &dyn System) -> Result<Option<Value>> {
        match self {
            Resource::File { path } => Ok(read_text(path)?.map(Value::from)),
            Resource::Block { path, comment } => {
                let text = read_text(path)?.unwrap_or_default();
                Ok(find_block(&text, comment)?.map(|b| Value::from(&text[b.body])))
            }
            Resource::Json { path, keys } => match read_text(path)? {
                Some(text) if !text.trim().is_empty() => Ok(jsonspan::get(&text, keys)?.map(Value::from)),
                _ => Ok(None),
            },
            Resource::Toml { path, keys } => {
                let doc = toml(&read_text(path)?.unwrap_or_default())?;
                let item = keys.iter().try_fold(doc.as_item(), |item, key| item.get(key));
                let value = item.and_then(|i| i.as_value()).cloned();
                Ok(value.map(|v| Value::from(v.decorated("", "").to_string())))
            }
            Resource::Ini { path, section, key } => {
                let text = read_text(path)?.unwrap_or_default();
                Ok(ini_find(&text, section, key).0.map(|r| Value::from(&text[r])))
            }
            Resource::Pref { domain, key, entry } => {
                let value = sys.pref(domain, key)?;
                let value = match (entry, value) {
                    (Some(e), Some(plist::Value::Dictionary(mut d))) => d.remove(e),
                    (Some(_), _) => None,
                    (None, v) => v,
                };
                value.map(|v| plist_text(&v).map(Value::from)).transpose()
            }
            Resource::Mac { setting } => sys.mac(*setting),
        }
    }

    pub fn write(&self, value: Option<&Value>, sys: &dyn System) -> Result<()> {
        if let Resource::Mac { setting } = self {
            return sys.set_mac(*setting, value);
        }
        let new = match value {
            Some(v) => Some(v.as_str().ok_or("Undertone saved a value it can't read back")?),
            None => None,
        };
        match self {
            Resource::File { path } => match new {
                Some(text) => write_text(path, text),
                None => remove_file(path),
            },
            Resource::Block { path, comment } => {
                let old = read_text(path)?;
                let text = old.clone().unwrap_or_default();
                let found = find_block(&text, comment)?;
                let Some(body) = new else {
                    let Some(b) = found else { return Ok(()) };
                    let rest = format!("{}{}", &text[..b.whole.start], &text[b.whole.end..]);
                    return if b.created && rest.is_empty() {
                        remove_file(path)
                    } else {
                        write_text(path, &rest)
                    };
                };
                if let Some(b) = found {
                    let new = format!("{}{body}{}", &text[..b.body.start], &text[b.body.end..]);
                    return write_text(path, &new);
                }
                let (open, close) = wrap(comment);
                let mut flags = String::new();
                if old.is_none() {
                    flags += " (new file)";
                }
                let newline = !text.is_empty() && !text.ends_with('\n');
                if newline {
                    flags += " (newline)";
                }
                let lead = if newline { "\n" } else { "" };
                write_text(
                    path,
                    &format!("{text}{lead}{open}{START}{flags}{close}\n{body}{open}{END}{close}\n"),
                )
            }
            Resource::Json { path, keys } => match (read_text(path)?, new) {
                (Some(text), Some(raw)) => {
                    let text = if text.trim().is_empty() { NEW_JSON } else { &text };
                    write_text(path, &jsonspan::set(text, keys, raw)?)
                }
                (Some(text), None) => match jsonspan::remove(&text, keys)?.as_str() {
                    NEW_JSON => remove_file(path),
                    text => write_text(path, text),
                },
                (None, Some(raw)) => write_text(path, &jsonspan::set(NEW_JSON, keys, raw)?),
                (None, None) => Ok(()),
            },
            Resource::Toml { path, keys } => {
                let old = read_text(path)?;
                let mut doc = toml(old.as_deref().unwrap_or_default())?;
                let (last, tables) = keys.split_last().ok_or("no setting was named")?;
                let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
                for key in tables {
                    if new.is_none() && !table.contains_key(key) {
                        return Ok(());
                    }
                    let item = table.entry(key).or_insert_with(toml_edit::table);
                    table = item.as_table_like_mut().ok_or("its settings look different than expected")?;
                }
                if let Some(raw) = new {
                    let mut value: toml_edit::Value =
                        raw.parse().map_err(|_| "Undertone saved a value it can't read back")?;
                    // Changing it in place keeps the spaces around it and any note after it.
                    if let Some(item) = table.get_mut(last) {
                        if let Some(old) = item.as_value() {
                            *value.decor_mut() = old.decor().clone();
                        }
                        *item = toml_edit::value(value);
                    } else {
                        table.insert(last, toml_edit::value(value));
                    }
                } else {
                    table.remove(last);
                    let empty = table.is_empty();
                    if let ([only], true) = (tables, empty) {
                        doc.remove(only);
                    }
                }
                let mut text = doc.to_string();
                // The TOML library writes plain line endings, whatever the file had.
                if old.is_some_and(|old| old.contains("\r\n")) {
                    text = text.replace("\r\n", "\n").replace('\n', "\r\n");
                }
                if new.is_none() && text.trim().is_empty() {
                    remove_file(path)
                } else {
                    write_text(path, &text)
                }
            }
            Resource::Ini { path, section, key } => {
                let text = read_text(path)?.ok_or("its settings file doesn't exist yet")?;
                let (value, line, insert) = ini_find(&text, section, key);
                let new = match (new, value, insert) {
                    (Some(v), Some(r), _) => format!("{}{v}{}", &text[..r.start], &text[r.end..]),
                    (Some(v), None, Some(at)) => format!("{}{key}={v}\n{}", &text[..at], &text[at..]),
                    // A later undo leaves the empty section behind, which apps ignore.
                    (Some(v), None, None) => {
                        let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
                        format!("{text}{gap}[{section}]\n{key}={v}\n")
                    }
                    (None, Some(_), _) => format!("{}{}", &text[..line.start], &text[line.end..]),
                    (None, None, _) => return Ok(()),
                };
                write_text(path, &new)
            }
            Resource::Pref { domain, key, entry } => {
                let new = new.map(plist_value).transpose()?;
                let Some(entry) = entry else {
                    return sys.set_pref(domain, key, new.as_ref());
                };
                let mut dict = match sys.pref(domain, key)? {
                    Some(plist::Value::Dictionary(d)) => d,
                    None => plist::Dictionary::new(),
                    Some(_) => return Err("its settings look different than expected".into()),
                };
                match new {
                    Some(v) => {
                        dict.insert(entry.clone(), v);
                    }
                    None => {
                        dict.remove(entry);
                    }
                }
                let empty = dict.is_empty();
                let value = plist::Value::Dictionary(dict);
                sys.set_pref(domain, key, (!empty).then_some(&value))
            }
            Resource::Mac { .. } => Ok(()),
        }
    }
}

fn toml(text: &str) -> Result<toml_edit::DocumentMut> {
    text.parse().map_err(|_| "its settings file has a mistake in it".into())
}

const NEW_JSON: &str = "{\n}\n";
const START: &str = ">>> Undertone";
const END: &str = "<<< Undertone";

struct Block {
    /// Includes the marker lines, and the newline Undertone may have added before them.
    whole: std::ops::Range<usize>,
    body: std::ops::Range<usize>,
    created: bool,
}

fn wrap(comment: &Comment) -> (&'static str, &'static str) {
    match comment {
        Comment::Hash => ("# ", ""),
        Comment::Css => ("/* ", " */"),
    }
}

fn find_block(text: &str, comment: &Comment) -> Result<Option<Block>> {
    let (open, close) = wrap(comment);
    let (start, end) = (format!("{open}{START}"), format!("{open}{END}{close}"));
    let mut at = 0;
    let mut head: Option<(usize, usize, &str)> = None;
    for line in text.split_inclusive('\n') {
        let next = at + line.len();
        if head.is_none() && line.starts_with(&start) {
            head = Some((at, next, line));
        } else if let (Some((from, body, mark)), true) = (head, line.trim_end() == end) {
            // Lines added below since then still need the newline Undertone added.
            let from =
                if from > 0 && mark.contains("(newline)") && next == text.len() { from - 1 } else { from };
            return Ok(Some(Block {
                whole: from..next,
                body: body..at,
                created: mark.contains("(new file)"),
            }));
        }
        at = next;
    }
    match head {
        Some(_) => Err("Undertone's lines in its settings file were partly removed".into()),
        None => Ok(None),
    }
}

type Span = std::ops::Range<usize>;

/// The value, its whole line, and where a new key would go.
fn ini_find(text: &str, section: &str, key: &str) -> (Option<Span>, Span, Option<usize>) {
    let mut at = 0;
    let mut insert = section.is_empty().then_some(0);
    let mut inside = section.is_empty();
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if bare.starts_with('[') {
            inside = bare == format!("[{section}]");
            if inside && line.ends_with('\n') {
                insert = Some(at + line.len());
            }
        } else if inside {
            if let Some(value) = bare.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                let end = at + bare.len();
                return (Some(end - value.len()..end), at..at + line.len(), insert);
            }
        }
        at += line.len();
    }
    (None, 0..0, insert)
}

pub(crate) fn plist_text(value: &plist::Value) -> Result<String> {
    let mut out = Vec::new();
    value.to_writer_xml(&mut out).map_err(|e| e.to_string())?;
    String::from_utf8(out).map_err(|e| e.to_string())
}

pub(crate) fn plist_value(text: &str) -> Result<plist::Value> {
    plist::Value::from_reader_xml(text.as_bytes()).map_err(|e| e.to_string())
}

pub(crate) fn read_text(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("couldn't read {}: {e}", path.display())),
    }
}

fn remove_file(path: &Path) -> Result<()> {
    // The person's own link stays; only the file behind it goes.
    let file = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    match fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("couldn't remove {}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Gets a file's contents to the disk before anything written after it, without waiting for the
/// drive to empty its cache, which takes many times longer. Some drives only know the slow way.
fn flush(file: &fs::File) -> std::io::Result<()> {
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_BARRIERFSYNC) } == -1 {
        return file.sync_all();
    }
    Ok(())
}

/// Replaces a file in one step. Follows symlinks, so linked dotfiles stay linked, and keeps permissions.
pub(crate) fn write_text(path: &Path, text: &str) -> Result<()> {
    let fail = |e: std::io::Error| format!("couldn't write {}: {e}", path.display());
    let mut target = path.to_path_buf();
    for _ in 0..16 {
        match fs::read_link(&target) {
            Ok(link) => target = target.parent().unwrap_or(Path::new("/")).join(link),
            Err(_) => break,
        }
    }
    let folder = target.parent().ok_or("that file has no folder")?;
    fs::create_dir_all(folder).map_err(fail)?;
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let temp = folder.join(format!(".{name}.undertone-{}", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        if let Ok(meta) = fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(text.as_bytes())?;
        flush(&file)?;
        fs::rename(&temp, &target)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temp);
        fail(e)
    })
}
