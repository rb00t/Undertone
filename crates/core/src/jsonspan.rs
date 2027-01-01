//! Changes one value inside JSON text and leaves every other byte alone,
//! including comments, key order and spacing.
use crate::system::Result;
use std::ops::Range;

struct Member {
    key: String,
    /// From just after the previous `{` or `,` to the end of the value.
    whole: Range<usize>,
    value: Range<usize>,
}

struct Scanner<'a> {
    text: &'a str,
    at: usize,
}

const BROKEN: &str = "its settings file isn't valid JSON";

impl<'a> Scanner<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn blank(&mut self) -> Result<()> {
        loop {
            let rest = &self.text[self.at..];
            if let Some(b' ' | b'\t' | b'\r' | b'\n') = self.peek() {
                self.at += 1;
            } else if rest.starts_with("//") {
                self.at += rest.find('\n').unwrap_or(rest.len());
            } else if rest.starts_with("/*") {
                self.at += rest.find("*/").ok_or(BROKEN)? + 2;
            } else {
                return Ok(());
            }
        }
    }

    fn string(&mut self) -> Result<Range<usize>> {
        let start = self.at;
        if self.peek() != Some(b'"') {
            return Err(BROKEN.into());
        }
        self.at += 1;
        loop {
            match self.peek().ok_or(BROKEN)? {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    return Ok(start..self.at);
                }
                _ => self.at += 1,
            }
        }
    }

    fn value(&mut self) -> Result<Range<usize>> {
        let start = self.at;
        match self.peek().ok_or(BROKEN)? {
            b'"' => return self.string(),
            b'{' => {
                self.members()?;
            }
            b'[' => {
                self.at += 1;
                loop {
                    self.blank()?;
                    match self.peek().ok_or(BROKEN)? {
                        b']' => break,
                        b',' => self.at += 1,
                        _ => {
                            self.value()?;
                        }
                    }
                }
                self.at += 1;
            }
            _ => {
                while !matches!(
                    self.peek(),
                    None | Some(b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n' | b'/')
                ) {
                    self.at += 1;
                }
                if serde_json::from_str::<serde_json::Value>(&self.text[start..self.at]).is_err() {
                    return Err(BROKEN.into());
                }
            }
        }
        Ok(start..self.at)
    }

    /// Reads an object and stops after its closing brace.
    fn members(&mut self) -> Result<Vec<Member>> {
        if self.peek() != Some(b'{') {
            return Err(BROKEN.into());
        }
        self.at += 1;
        let mut out = Vec::new();
        let mut from = self.at;
        loop {
            self.blank()?;
            match self.peek().ok_or(BROKEN)? {
                b'}' => {
                    self.at += 1;
                    return Ok(out);
                }
                b',' => {
                    self.at += 1;
                    from = self.at;
                }
                _ => {
                    let key = self.string()?;
                    let key = serde_json::from_str(&self.text[key]).map_err(|_| BROKEN)?;
                    self.blank()?;
                    if self.peek() != Some(b':') {
                        return Err(BROKEN.into());
                    }
                    self.at += 1;
                    self.blank()?;
                    let value = self.value()?;
                    out.push(Member { key, whole: from..value.end, value });
                }
            }
        }
    }
}

/// The members of the object that starts at `at` (or later, after blanks).
fn object(text: &str, at: usize) -> Result<(usize, Vec<Member>, usize)> {
    let mut s = Scanner { text, at };
    s.blank()?;
    let open = s.at;
    let members = s.members()?;
    Ok((open, members, s.at))
}

fn root(text: &str) -> Result<(usize, Vec<Member>)> {
    let bom = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let (open, members, end) = object(text, bom)?;
    let mut s = Scanner { text, at: end };
    s.blank()?;
    if s.at != text.len() {
        return Err(BROKEN.into());
    }
    Ok((open, members))
}

/// The raw text of the value at `keys`.
pub fn get<'a>(text: &'a str, keys: &[String]) -> Result<Option<&'a str>> {
    let (_, mut members) = root(text)?;
    for (i, key) in keys.iter().enumerate() {
        let Some(m) = members.iter().rfind(|m| m.key == *key) else { return Ok(None) };
        if i + 1 == keys.len() {
            return Ok(Some(&text[m.value.clone()]));
        }
        if !text[m.value.clone()].starts_with('{') {
            return Ok(None);
        }
        members = object(text, m.value.start)?.1;
    }
    Ok(None)
}

pub fn set(text: &str, keys: &[String], raw: &str) -> Result<String> {
    let (mut open, mut members) = root(text)?;
    for (i, key) in keys.iter().enumerate() {
        let last = i + 1 == keys.len();
        let found = members.iter().rfind(|m| m.key == *key);
        let nested = found.is_some_and(|m| text[m.value.clone()].starts_with('{'));
        match found {
            Some(m) if !last && nested => {
                let (o, inner, _) = object(text, m.value.start)?;
                (open, members) = (o, inner);
            }
            _ => {
                // Wrap the value in any objects that don't exist yet.
                let value =
                    keys[i + 1..].iter().rev().fold(raw.to_string(), |v, k| format!("{{{}: {v}}}", quote(k)));
                if let Some(m) = found {
                    return Ok(splice(text, m.value.clone(), &value));
                }
                let after = &text[open + 1..];
                let space = &after[..after.len() - after.trim_start().len()];
                let new = if members.is_empty() {
                    format!("{}: {value}", quote(key))
                } else {
                    format!("{space}{}: {value},", quote(key))
                };
                return Ok(splice(text, open + 1..open + 1, &new));
            }
        }
    }
    Err("no setting was named".into())
}

/// Removes the value, and any parent object that this leaves empty.
pub fn remove(text: &str, keys: &[String]) -> Result<String> {
    let mut keys = keys.to_vec();
    loop {
        let (_, mut members) = root(text)?;
        for key in &keys[..keys.len() - 1] {
            let Some(m) = members.iter().rfind(|m| m.key == *key) else { return Ok(text.into()) };
            members = object(text, m.value.start)?.1;
        }
        let Some(i) = members.iter().rposition(|m| m.key == keys[keys.len() - 1]) else {
            return Ok(text.into());
        };
        if members.len() == 1 && keys.len() > 1 {
            keys.pop();
            continue;
        }
        let range = if let Some(next) = members.get(i + 1) {
            members[i].whole.start..next.whole.start
        } else if i > 0 {
            members[i - 1].whole.end..members[i].whole.end
        } else {
            members[i].whole.clone()
        };
        return Ok(splice(text, range, ""));
    }
}

fn quote(key: &str) -> String {
    serde_json::Value::from(key).to_string()
}

fn splice(text: &str, range: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..range.start], &text[range.end..])
}
