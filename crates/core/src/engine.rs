//! Preview, apply, undo and restore, with a journal that survives crashes.
use crate::adapters::{self, Adapter, Choice, Group, Target};
use crate::resource::{read_text, write_text, Resource};
use crate::system::{Result, System};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;

const MAX_STEPS: usize = 20;

/// A row in the window: something Undertone can theme on this Mac.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    /// What will happen, in a few words.
    pub note: String,
    /// False when it can't be themed right now.
    pub ready: bool,
    /// macOS keeps Undertone out until the person allows it.
    pub locked: bool,
    /// Set while the app is open and has to close before its settings can change.
    pub open: Option<OpenApp>,
}

/// An app to close first and open again afterwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenApp {
    pub name: &'static str,
    pub bundle: &'static str,
    pub reopen_with: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// The person has to do something first, such as quit the app.
    NeedsYou,
    /// Someone changed it after Undertone did, so it was left alone.
    KeptYours,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub name: String,
    pub outcome: Outcome,
    pub note: String,
}

#[derive(Clone, Deserialize)]
struct Change {
    item: String,
    resource: Resource,
    before: Option<Value>,
    after: Option<Value>,
    /// Set only while an apply runs: what was there just before it. A crash can leave that behind.
    #[serde(default)]
    earlier: Option<Value>,
}

impl Change {
    /// Whether Undertone put `now` there.
    fn wrote(&self, now: &Option<Value>) -> bool {
        self.resource.same(now, &self.after)
            || (self.earlier.is_some() && self.resource.same(now, &self.earlier))
    }
}

/// `before` is the value from before Undertone, `after` the last one it wrote.
#[derive(Clone, Default, Deserialize)]
struct State {
    /// The choice before each step, then the current one.
    labels: Vec<String>,
    steps: Vec<Vec<Change>>,
    ledger: BTreeMap<String, Change>,
}

/// How the history is saved. Each step starts where the one before ended, so most values come up
/// several times. They are listed once, and the changes hold their places in that list.
/// Version 0.1 saved a plain `State`, which can still be read.
#[derive(Serialize, Deserialize)]
struct Saved<V> {
    format: u32,
    labels: Vec<String>,
    values: Vec<V>,
    history: Vec<Vec<SavedChange>>,
    originals: Vec<SavedChange>,
}

const FORMAT: u32 = 2;

#[derive(Serialize, Deserialize)]
struct SavedChange {
    item: String,
    resource: Resource,
    before: Option<usize>,
    after: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earlier: Option<usize>,
}

impl State {
    fn to_text(&self) -> Result<String> {
        let mut values: Vec<&Value> = Vec::new();
        let mut places: HashMap<&Value, usize> = HashMap::new();
        let mut save = |c| save_change(c, &mut values, &mut places);
        let history = self.steps.iter().map(|step| step.iter().map(&mut save).collect()).collect();
        let originals = self.ledger.values().map(&mut save).collect();
        let labels = self.labels.clone();
        serde_json::to_string(&Saved { format: FORMAT, labels, values, history, originals })
            .map_err(|e| e.to_string())
    }

    fn from_text(text: &str) -> Result<State> {
        if !text.starts_with("{\"format\":") {
            return serde_json::from_str(text).map_err(|e| e.to_string());
        }
        let saved: Saved<Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if saved.format != FORMAT {
            return Err("a newer version of Undertone wrote it".into());
        }
        let value = |place: Option<usize>| {
            place.map(|i| saved.values.get(i).cloned().ok_or("a value is missing")).transpose()
        };
        let load = |c: SavedChange| -> Result<Change> {
            Ok(Change {
                before: value(c.before)?,
                after: value(c.after)?,
                earlier: value(c.earlier)?,
                item: c.item,
                resource: c.resource,
            })
        };
        let steps = saved.history.into_iter().map(|step| step.into_iter().map(load).collect());
        let ledger = saved.originals.into_iter().map(|c| load(c).map(|c| (c.resource.id(), c)));
        Ok(State {
            labels: saved.labels,
            steps: steps.collect::<Result<_>>()?,
            ledger: ledger.collect::<Result<_>>()?,
        })
    }
}

fn save_change<'a>(
    c: &'a Change,
    values: &mut Vec<&'a Value>,
    places: &mut HashMap<&'a Value, usize>,
) -> SavedChange {
    let mut place = |value: &'a Option<Value>| {
        value.as_ref().map(|v| {
            *places.entry(v).or_insert_with(|| {
                values.push(v);
                values.len() - 1
            })
        })
    };
    SavedChange {
        item: c.item.clone(),
        resource: c.resource.clone(),
        before: place(&c.before),
        after: place(&c.after),
        earlier: place(&c.earlier),
    }
}

pub struct Engine {
    sys: Arc<dyn System>,
    adapters: Vec<Box<dyn Adapter>>,
    path: PathBuf,
    state: State,
}

impl Engine {
    pub fn open(sys: Arc<dyn System>) -> Result<Engine> {
        Engine::with(sys, adapters::all())
    }

    pub fn with(sys: Arc<dyn System>, adapters: Vec<Box<dyn Adapter>>) -> Result<Engine> {
        let path = adapters::support(&*sys).join("state.json");
        let mut engine = Engine { sys, adapters, path, state: State::default() };
        engine.refresh()?;
        Ok(engine)
    }

    /// Reads the history again, in case another copy of Undertone changed it.
    pub fn refresh(&mut self) -> Result<()> {
        self.state = match read_text(&self.path)? {
            Some(text) => State::from_text(&text).map_err(|e| {
                format!("Undertone's undo history can't be read ({e}). It is at {}", self.path.display())
            })?,
            None => State::default(),
        };
        Ok(())
    }

    /// Waits for any other copy of Undertone to finish. The lock ends when the file is dropped.
    fn begin(&mut self) -> Result<File> {
        let text = |e: std::io::Error| format!("Undertone's folder can't be used: {e}");
        std::fs::create_dir_all(self.path.parent().unwrap_or(&self.path)).map_err(text)?;
        let file = File::options().create(true).append(true).open(self.path.with_extension("lock"));
        let file = file.map_err(text)?;
        file.lock().map_err(text)?;
        self.refresh()?;
        Ok(file)
    }

    pub fn items(&self) -> Vec<Item> {
        let sys = &*self.sys;
        self.adapters
            .iter()
            .filter_map(|a| {
                let (note, ready, locked) = match a.detect(sys)? {
                    Target::Ready(note) => (note, true, false),
                    Target::Unavailable(why) => (why, false, false),
                    Target::Locked => ("macOS needs your permission".into(), false, true),
                };
                let open = open_app(&**a, sys);
                let note = if ready && open.is_some() { "Has to close and reopen".into() } else { note };
                Some(Item { id: a.id(), name: a.name(), group: a.group(), note, ready, locked, open })
            })
            .collect()
    }

    /// The open apps that have to close before they can get this palette. One that has these
    /// colors already can stay open.
    pub fn to_close(&self, choice: &Choice, ids: &[&str]) -> Vec<OpenApp> {
        let sys = &*self.sys;
        let wanted = self.adapters.iter().filter(|a| ids.contains(&a.id()));
        wanted
            .filter(|a| matches!(a.detect(sys), Some(Target::Ready(_))))
            .filter_map(|a| open_app(&**a, sys).filter(|_| !has_already(&**a, choice, sys)))
            .collect()
    }

    pub fn can_undo(&self) -> bool {
        !self.state.steps.is_empty()
    }

    pub fn can_restore(&self) -> bool {
        !self.state.ledger.is_empty()
    }

    /// What undo would change.
    pub fn undo_ids(&self) -> BTreeSet<String> {
        self.state.steps.last().into_iter().flatten().map(|c| c.item.clone()).collect()
    }

    /// What restore would change.
    pub fn restore_ids(&self) -> BTreeSet<String> {
        self.state.ledger.values().map(|c| c.item.clone()).collect()
    }

    /// The palette applied last, if it hasn't been undone.
    pub fn current(&self) -> Option<&str> {
        self.state.labels.last().map(String::as_str)
    }

    pub fn apply(&mut self, choice: &Choice, ids: &[&str]) -> Result<Vec<Report>> {
        let _lock = self.begin()?;
        let sys = self.sys.clone();
        let mut reports = Vec::new();
        let mut planned: Vec<(usize, Vec<Change>)> = Vec::new();
        for (i, a) in self.adapters.iter().enumerate().filter(|(_, a)| ids.contains(&a.id())) {
            if !matches!(a.detect(&*sys), Some(Target::Ready(_))) {
                continue;
            }
            if blocked(&**a, &*sys) {
                reports.push(if has_already(&**a, choice, &*sys) {
                    report(&**a, Outcome::Done, String::new())
                } else {
                    needs_quit(&**a)
                });
                continue;
            }
            match plan(&**a, choice, &*sys) {
                Ok(changes) => planned.push((i, changes)),
                Err(why) => reports.push(report(&**a, Outcome::Failed, why)),
            }
        }

        // Save what everything looked like before touching any of it.
        let old_state = self.state.clone();
        let old_ledger: BTreeMap<String, Option<Change>> = planned
            .iter()
            .flat_map(|(_, c)| c)
            .map(|c| (c.resource.id(), self.state.ledger.get(&c.resource.id()).cloned()))
            .collect();
        for (i, change) in planned.iter().flat_map(|(i, c)| c.iter().map(move |c| (i, c))) {
            let original = match self.state.ledger.get(&change.resource.id()) {
                Some(known) if known.wrote(&change.before) => known.before.clone(),
                // First change, or someone else changed it since: this is what to go back to.
                _ => {
                    let theirs = |v| self.adapters[*i].without_ours(&change.resource, v);
                    change.before.as_ref().and_then(theirs).or_else(|| change.before.clone())
                }
            };
            self.state.ledger.insert(
                change.resource.id(),
                Change { before: original, earlier: change.before.clone(), ..change.clone() },
            );
        }
        self.state.steps.push(planned.iter().flat_map(|(_, c)| c.clone()).collect());
        self.state.labels.push(choice.label());
        if let Err(why) = self.save() {
            self.state = old_state;
            return Err(why);
        }

        let mut failed = Vec::new();
        for (i, changes) in &mut planned {
            let a = &*self.adapters[*i];
            match write_all(changes, &*sys) {
                Ok(()) => {
                    let note = a.after(&*sys, true);
                    reports.push(report(a, Outcome::Done, note));
                }
                Err(why) => {
                    reports.push(report(a, Outcome::Failed, why));
                    for c in changes.iter() {
                        let id = c.resource.id();
                        match old_ledger.get(&id).cloned().flatten() {
                            Some(old) => self.state.ledger.insert(id, old),
                            None => self.state.ledger.remove(&id),
                        };
                    }
                    failed.push(*i);
                }
            }
        }
        // macOS may store a value in its own form, so remember what it actually kept.
        let done: Vec<Change> =
            planned.into_iter().filter(|(i, _)| !failed.contains(i)).flat_map(|(_, c)| c).collect();
        for c in &done {
            if let Some(entry) = self.state.ledger.get_mut(&c.resource.id()) {
                entry.after = c.after.clone();
                entry.earlier = None;
            }
        }
        self.state.steps.pop();
        // Without a real change there is nothing to undo, and Undo would seem to do nothing.
        if done.iter().all(|c| c.resource.same(&c.before, &c.after)) {
            self.state.labels.pop();
        } else {
            self.state.steps.push(done);
            if self.state.steps.len() > MAX_STEPS {
                self.state.steps.remove(0);
                self.state.labels.remove(0);
            }
        }
        self.finish()?;
        Ok(self.in_order(reports))
    }

    /// Goes back to how things were before the last apply.
    pub fn undo(&mut self) -> Result<Vec<Report>> {
        let _lock = self.begin()?;
        let Some(step) = self.state.steps.pop() else { return Ok(Vec::new()) };
        let (reports, left) = self.put_back(step);
        if left.is_empty() {
            self.state.labels.pop();
        } else {
            self.state.steps.push(left);
        }
        self.finish()?;
        Ok(reports)
    }

    /// Puts back everything Undertone ever changed.
    pub fn restore(&mut self) -> Result<Vec<Report>> {
        let _lock = self.begin()?;
        let all = self.state.ledger.values().cloned().collect();
        let (reports, left) = self.put_back(all);
        self.state.steps.clear();
        self.state.labels.clear();
        self.state.ledger = left.into_iter().map(|c| (c.resource.id(), c)).collect();
        self.finish()?;
        Ok(reports)
    }

    /// Returns the reports, and the changes that have to wait.
    fn put_back(&mut self, changes: Vec<Change>) -> (Vec<Report>, Vec<Change>) {
        let sys = self.sys.clone();
        let mut groups: BTreeMap<String, Vec<Change>> = BTreeMap::new();
        for c in changes {
            groups.entry(c.item.clone()).or_default().push(c);
        }
        let mut reports = Vec::new();
        let mut left = Vec::new();
        for (id, mut changes) in groups {
            let Some(a) = self.adapters.iter().find(|a| a.id() == id) else {
                left.extend(changes);
                continue;
            };
            if blocked(&**a, &*sys) {
                reports.push(needs_quit(&**a));
                left.extend(changes);
                continue;
            }
            // Settings go back before the files they point to, so the reverse of how they were written.
            changes.reverse();
            changes.sort_by_key(|c| matches!(c.resource, Resource::File { .. }));
            let running = a.bundle().and_then(|b| sys.app(b)).is_some_and(|app| app.running);
            let mut wait = running && a.needs_a_moment();
            let mut kept = false;
            let mut error = None;
            for c in changes {
                if wait && c.before.is_none() && matches!(c.resource, Resource::File { .. }) {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    wait = false;
                }
                let mut in_list = false;
                let result = c.resource.read(&*sys).and_then(|now| {
                    if c.resource.same(&now, &c.before) {
                        Ok(true)
                    } else if c.wrote(&now) {
                        c.resource.write(c.before.as_ref(), &*sys).map(|()| true)
                    } else {
                        let theirs = |v: &Option<Value>| a.without_ours(&c.resource, v.as_ref()?);
                        let Some(list) = theirs(&now) else { return Ok(false) };
                        if theirs(&c.before).is_none() {
                            return c.resource.write(Some(&list), &*sys).map(|()| true);
                        }
                        // Undertone was in the list before this step too, so it stays for now.
                        if let Some(entry) = self.state.ledger.get_mut(&c.resource.id()) {
                            entry.before = Some(list);
                            entry.after = now;
                        }
                        in_list = true;
                        Ok(true)
                    }
                });
                let key = c.resource.id();
                match result {
                    Ok(true) if in_list => {}
                    Ok(true) => {
                        let back = self.state.ledger.get(&key).is_some_and(|e| e.before == c.before);
                        if back {
                            self.state.ledger.remove(&key);
                        } else if let Some(entry) = self.state.ledger.get_mut(&key) {
                            entry.after = c.before.clone();
                        }
                    }
                    Ok(false) => {
                        kept = true;
                        self.state.ledger.remove(&key);
                    }
                    Err(why) => {
                        error = Some(why);
                        left.push(c);
                    }
                }
            }
            let note = a.after(&*sys, false);
            reports.push(match error {
                Some(why) => report(&**a, Outcome::Failed, why),
                None if kept => {
                    report(&**a, Outcome::KeptYours, "Changed since, so that part was left alone".into())
                }
                None => report(&**a, Outcome::Done, note),
            });
        }
        (self.in_order(reports), left)
    }

    fn in_order(&self, mut reports: Vec<Report>) -> Vec<Report> {
        reports.sort_by_key(|r| self.adapters.iter().position(|a| a.name() == r.name));
        reports
    }

    fn save(&self) -> Result<()> {
        write_text(&self.path, &self.state.to_text()?)
    }

    /// Saves, then waits until the drive has everything, so a finished job survives a power cut.
    fn finish(&self) -> Result<()> {
        self.save()?;
        // Everything is saved already. Some drives can't promise more than that.
        let _ = File::open(&self.path).and_then(|file| file.sync_all());
        Ok(())
    }
}

fn blocked(a: &dyn Adapter, sys: &dyn System) -> bool {
    a.needs_quit() && a.bundle().and_then(|b| sys.app(b)).is_some_and(|app| app.running)
}

fn open_app(a: &dyn Adapter, sys: &dyn System) -> Option<OpenApp> {
    let bundle = a.bundle().filter(|_| blocked(a, sys))?;
    Some(OpenApp { name: a.name(), bundle, reopen_with: a.reopen_with() })
}

fn has_already(a: &dyn Adapter, choice: &Choice, sys: &dyn System) -> bool {
    plan(a, choice, sys).is_ok_and(|all| all.iter().all(|c| c.resource.same(&c.before, &c.after)))
}

fn report(a: &dyn Adapter, outcome: Outcome, note: String) -> Report {
    Report { name: a.name().into(), outcome, note }
}

fn needs_quit(a: &dyn Adapter) -> Report {
    report(a, Outcome::NeedsYou, format!("{} is open, so it still has its old colors", a.name()))
}

fn plan(a: &dyn Adapter, choice: &Choice, sys: &dyn System) -> Result<Vec<Change>> {
    a.edits(sys, choice)?
        .into_iter()
        .map(|(resource, after)| {
            let before = resource.read(sys)?;
            Ok(Change { item: a.id().into(), resource, before, after: Some(after), earlier: None })
        })
        .collect()
}

/// Writes every change, or none: a failure puts the earlier ones back.
fn write_all(changes: &mut [Change], sys: &dyn System) -> Result<()> {
    for i in 0..changes.len() {
        let c = &mut changes[i];
        // Leaves a file alone that already says this. Some apps reload on any change.
        if c.before == c.after {
            continue;
        }
        let result =
            c.resource.write(c.after.as_ref(), sys).and_then(|()| c.resource.read(sys)).and_then(|now| {
                // macOS may store the same setting in a slightly different form.
                let own_form = matches!(c.resource, Resource::Mac { .. } | Resource::Pref { .. });
                if now == c.after || (own_form && now.is_some() && now != c.before) {
                    c.after = now;
                    Ok(())
                } else {
                    Err("the change didn't stick".into())
                }
            });
        if let Err(why) = result {
            for c in changes[..=i].iter().rev() {
                let _ = c.resource.write(c.before.as_ref(), sys);
            }
            return Err(why);
        }
    }
    Ok(())
}
