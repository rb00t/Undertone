//! The main window: preview on the left, what will change on the right.
use crate::button::MainButton;
use crate::chip::Chip;
use crate::dot::Dot;
use crate::paint::*;
use crate::setup;
use crate::stage::Stage;
use crate::welcome;
use crate::worker::{self, Job, Loaded, Source, Status};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use undertone_core::{Choice, Engine, Group, Item, OpenApp, Outcome, Report, Result};
use undertone_macos::prefs;
use undertone_macos::wallpaper::{self, Display};
use undertone_palette::*;

const PANEL: f64 = 316.0;
const DECK: f64 = 176.0;
/// Where this copy of the app keeps its choices, so a test copy never touches the real one's.
fn bundle() -> String {
    let id = NSBundle::mainBundle().bundleIdentifier();
    id.map_or_else(|| "io.github.undertone.Undertone".into(), |id| id.to_string())
}
const FRAMES: u32 = 12;
const PROJECT: &str = "https://github.com/rb00t/Undertone";
const FILES_AND_FOLDERS: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_FilesAndFolders";

struct Row {
    item: Item,
    name: Retained<NSTextField>,
    note: Retained<NSTextField>,
    switch: Retained<NSSwitch>,
    /// Takes the switch's place while macOS keeps Undertone out.
    allow: Retained<NSButton>,
}

struct Ui {
    window: Retained<NSWindow>,
    root: Retained<Plain>,
    stage: Retained<Stage>,
    deck: Retained<Plain>,
    chips: Vec<Retained<Chip>>,
    panel: Retained<Plain>,
    look: Retained<NSSegmentedControl>,
    source: Retained<NSPopUpButton>,
    dots: Vec<Retained<Dot>>,
    dots_label: Retained<NSTextField>,
    follow: Retained<NSSwitch>,
    follow_label: Retained<NSTextField>,
    follow_note: Retained<NSTextField>,
    scroll: Retained<NSScrollView>,
    list: Retained<Plain>,
    status: Retained<NSTextField>,
    apply: Retained<MainButton>,
    undo: Retained<NSButton>,
    /// Shown instead of the preview when the wallpaper can't be read.
    help: Retained<Plain>,
    help_title: Retained<NSTextField>,
    help_text: Retained<NSTextField>,
    choose: Retained<NSButton>,
}

#[derive(Default)]
struct Model {
    displays: Vec<Display>,
    source: Option<Source>,
    /// The picture as it is, and with palettes built on the color the person picked.
    picture: Option<WallpaperColors>,
    colors: Option<WallpaperColors>,
    /// Which of the picture's colors that is, once one was picked.
    main: Option<usize>,
    /// Apply again whenever the wallpaper changes.
    follow: bool,
    /// The request that loads a new wallpaper, for following it.
    new_wallpaper: Option<u32>,
    /// The wallpaper changed and the new colors aren't applied yet.
    changed: bool,
    /// Quit was asked for while work was going on.
    quitting: bool,
    problem: Option<String>,
    style: Option<Style>,
    /// 0 light, 1 dark, 2 auto.
    look: isize,
    off: BTreeSet<String>,
    notes: HashMap<String, (Outcome, String)>,
    busy: bool,
    can_undo: bool,
    can_restore: bool,
    /// Ids that undo and restore would change.
    undo: BTreeSet<String>,
    restore: BTreeSet<String>,
    message: String,
    shown: Option<Palette>,
    from: Option<Palette>,
    frame: u32,
    request: u32,
    was_dark: bool,
}

#[derive(Default)]
struct Ivars {
    ui: OnceCell<Ui>,
    model: RefCell<Model>,
    rows: RefCell<Vec<Row>>,
    heads: RefCell<Vec<Retained<NSTextField>>>,
    jobs: OnceCell<Sender<Job>>,
    animating: Cell<bool>,
}

// A flipped view filled with one color.
define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertonePlain"]
    #[ivars = Cell<Option<Rgb>>]
    struct Plain;

    impl Plain {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            if let Some(c) = self.ivars().get() {
                fill(self.bounds(), c);
            }
        }
    }
);

impl Plain {
    fn new(mtm: MainThreadMarker) -> Retained<Plain> {
        let this = Plain::alloc(mtm).set_ivars(Cell::new(None));
        unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 10.0, 10.0)] }
    }

    fn paint(&self, c: Rgb) {
        self.ivars().set(Some(c));
        self.setNeedsDisplay(true);
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "UndertoneApp"]
    #[ivars = Ivars]
    struct App;

    unsafe impl NSObjectProtocol for App {}

    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            // At login it only has to follow the wallpaper. Clicking its Dock icon shows the window.
            let follows = matches!(prefs::get(&bundle(), "FollowWallpaper"), Ok(Some(on)) if on.as_boolean() == Some(true));
            if setup::opened_by_login() && follows {
                return self.build();
            }
            if self.offer_move() {
                return;
            }
            self.show();
            self.welcome_once();
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, visible: bool) -> bool {
            if !visible {
                self.show();
            }
            true
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quits(&self, _: &NSApplication) -> bool {
            // Following goes on without the window.
            !self.ivars().model.borrow().follow
        }

        /// Quitting halfway would leave apps closed that Undertone promised to open again.
        #[unsafe(method(applicationShouldTerminate:))]
        fn may_quit(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            let mut m = self.ivars().model.borrow_mut();
            m.quitting = m.busy;
            if m.busy {
                NSApplicationTerminateReply::TerminateLater
            } else {
                NSApplicationTerminateReply::TerminateNow
            }
        }

        /// A picture dropped on the Dock icon or opened with Undertone.
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            let path = urls.firstObject().and_then(|u| u.path());
            if let Some(path) = path {
                self.show();
                self.load(Source::File(path.to_string().into()));
            }
        }

        #[unsafe(method(applicationDidBecomeActive:))]
        fn active(&self, _: &NSNotification) {
            // Apps may have been opened, closed or installed meanwhile.
            self.send(Job::Refresh);
        }
    }

    unsafe impl NSWindowDelegate for App {
        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _: &NSNotification) {
            self.layout();
        }
    }

    impl App {
        #[unsafe(method(pickPalette:))]
        fn pick_palette(&self, chip: &NSButton) {
            self.ivars().model.borrow_mut().style = Style::ALL.get(chip.tag() as usize).copied();
            self.chosen();
        }

        #[unsafe(method(nextPalette:))]
        fn next_palette(&self, _: Option<&AnyObject>) {
            self.step(1);
        }

        #[unsafe(method(previousPalette:))]
        fn previous_palette(&self, _: Option<&AnyObject>) {
            self.step(4);
        }

        #[unsafe(method(pickLook:))]
        fn pick_look(&self, control: &NSSegmentedControl) {
            self.ivars().model.borrow_mut().look = control.selectedSegment();
            self.chosen();
        }

        #[unsafe(method(pickMain:))]
        fn pick_main(&self, dot: &NSButton) {
            {
                let mut m = self.ivars().model.borrow_mut();
                m.main = Some(dot.tag() as usize);
                let m = &mut *m;
                m.colors = m.picture.as_ref().map(|c| {
                    let picked = c.choices().get(dot.tag() as usize).copied();
                    picked.map_or_else(|| c.clone(), |color| c.based_on(color))
                });
            }
            self.chosen();
        }

        #[unsafe(method(toggleFollow:))]
        fn toggle_follow(&self, switch: &NSSwitch) {
            {
                let mut m = self.ivars().model.borrow_mut();
                m.follow = switch.state() == NSControlStateValueOn;
                m.changed = false;
            }
            self.remember();
            self.refresh_controls();
            let on = switch.state() == NSControlStateValueOn;
            if !on && setup::opens_at_login() {
                let alert = self.alert(
                    "Stop opening Undertone when you log in?",
                    "Without following the wallpaper, there is nothing for it to do at login.",
                    &["Stop Opening at Login", "Keep It"],
                );
                if alert == NSAlertFirstButtonReturn {
                    self.set_login(false);
                }
            }
            if on && !setup::opens_at_login() {
                let alert = self.alert(
                    "Open Undertone when you log in?",
                    "It keeps following your wallpaper after you close this window, but not after you quit it or restart your Mac. Opening at login takes care of that, without showing the window.",
                    &["Open at Login", "Not Now"],
                );
                if alert == NSAlertFirstButtonReturn {
                    self.set_login(true);
                }
            }
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _: Option<&AnyObject>) {
            self.set_login(!setup::opens_at_login());
        }

        #[unsafe(method(allOn:))]
        fn all_on(&self, _: Option<&AnyObject>) {
            self.switch_all(true);
        }

        #[unsafe(method(allOff:))]
        fn all_off(&self, _: Option<&AnyObject>) {
            self.switch_all(false);
        }

        #[unsafe(method(showWelcome:))]
        fn how_it_works(&self, _: Option<&AnyObject>) {
            self.show_welcome();
        }

        #[unsafe(method(openProject:))]
        fn open_project(&self, _: Option<&AnyObject>) {
            open_page(PROJECT);
        }

        #[unsafe(method(reportProblem:))]
        fn report_problem(&self, _: Option<&AnyObject>) {
            open_page(&format!("{PROJECT}/issues"));
        }

        #[unsafe(method(closeWelcome:))]
        fn close_welcome(&self, _: Option<&AnyObject>) {
            let window = &self.ui().window;
            if let Some(sheet) = window.attachedSheet() {
                window.endSheet(&sheet);
            }
        }

        #[unsafe(method(pickSource:))]
        fn pick_source(&self, menu: &NSPopUpButton) {
            let i = menu.indexOfSelectedItem() as usize;
            let display = self.ivars().model.borrow().displays.get(i).cloned();
            match display {
                Some(d) => self.load(Source::Display(d)),
                None if i + 1 == menu.numberOfItems() as usize => self.ask_for_image(),
                // The picture that is already in use.
                None => {}
            }
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, switch: &NSSwitch) {
            let rows = self.ivars().rows.borrow();
            let Some(row) = rows.get(switch.tag() as usize) else { return };
            let mut m = self.ivars().model.borrow_mut();
            if switch.state() == NSControlStateValueOn {
                m.off.remove(row.item.id);
            } else {
                m.off.insert(row.item.id.into());
            }
            drop((rows, m));
            self.remember_switches();
            self.clear_message();
        }

        #[unsafe(method(applyPalette:))]
        fn apply_palette(&self, _: Option<&AnyObject>) {
            let Some(choice) = self.choice() else { return };
            let ids = self.wanted();
            if ids.is_empty() {
                return;
            }
            let mut open = self.open_apps(|id| ids.contains(&id));
            if !open.is_empty() {
                // Those that have these colors already can stay open.
                if let Ok(engine) = crate::mac().and_then(|m| Engine::open(Arc::new(m))) {
                    open = engine.to_close(&choice, &ids);
                }
            }
            let Some(open) = self.ask_to_close(open) else { return };
            self.start(&doing("Applying…", &open), Job::Apply(Box::new(choice), ids, open));
        }

        #[unsafe(method(undoPalette:))]
        fn undo_palette(&self, _: Option<&AnyObject>) {
            let (can, ids) = {
                let m = self.ivars().model.borrow();
                (m.can_undo && !m.busy, m.undo.clone())
            };
            if !can {
                return;
            }
            let Some(open) = self.ask_to_close(self.open_apps(|id| ids.contains(id))) else { return };
            self.start(&doing("Undoing…", &open), Job::Undo(open));
        }

        #[unsafe(method(restoreOriginals:))]
        fn restore_originals(&self, _: Option<&AnyObject>) {
            let alert = NSAlert::new(self.mtm());
            alert.setMessageText(&NSString::from_str("Restore your original setup?"));
            alert.setInformativeText(&NSString::from_str(
                "Everything Undertone changed goes back to how it was before you first used it. Changes you made yourself stay.",
            ));
            alert.addButtonWithTitle(&NSString::from_str("Restore"));
            alert.addButtonWithTitle(&NSString::from_str("Cancel"));
            if alert.runModal() == NSAlertFirstButtonReturn {
                let ids = self.ivars().model.borrow().restore.clone();
                let Some(open) = self.ask_to_close(self.open_apps(|id| ids.contains(id))) else { return };
                self.start(&doing("Restoring…", &open), Job::Restore(open));
            }
        }

        /// Explains the permission, then opens the place where only the person can give it.
        #[unsafe(method(allowAccess:))]
        fn allow_access(&self, button: &NSButton) {
            let name = match self.ivars().rows.borrow().get(button.tag() as usize) {
                Some(row) => row.item.name,
                None => return,
            };
            let alert = NSAlert::new(self.mtm());
            alert.setMessageText(&NSString::from_str(&format!("Let Undertone color {name}?")));
            alert.setInformativeText(&NSString::from_str(&format!(
                "macOS protects this browser's folder because it also holds things like your history. Undertone changes only the theme settings in it.\n\nIn System Settings, find Undertone under Files & Folders and turn on {name}. If Undertone isn't listed, add it with the + button. Then come back, press Allow again, and choose Reopen Undertone.",
            )));
            alert.addButtonWithTitle(&NSString::from_str("Open System Settings"));
            alert.addButtonWithTitle(&NSString::from_str("Reopen Undertone"));
            alert.addButtonWithTitle(&NSString::from_str("Cancel"));
            let answer = alert.runModal();
            if answer == NSAlertSecondButtonReturn {
                if setup::bundle().is_some_and(|app| setup::open_after_quit(&app)) {
                    NSApplication::sharedApplication(self.mtm()).terminate(None);
                }
            } else if answer == NSAlertFirstButtonReturn {
                if let Some(url) = NSURL::URLWithString(&NSString::from_str(FILES_AND_FOLDERS)) {
                    NSWorkspace::sharedWorkspace().openURL(&url);
                }
            }
        }

        #[unsafe(method(chooseImage:))]
        fn choose_image(&self, _: Option<&AnyObject>) {
            self.ask_for_image();
        }

        #[unsafe(method(useWallpaper:))]
        fn use_wallpaper(&self, _: Option<&AnyObject>) {
            self.load_wallpaper();
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            self.check_wallpaper();
        }

        #[unsafe(method(frame:))]
        fn frame(&self, timer: &NSTimer) {
            let done = {
                let mut m = self.ivars().model.borrow_mut();
                m.frame += 1;
                m.frame >= FRAMES
            };
            if done {
                timer.invalidate();
                self.ivars().animating.set(false);
            }
            self.wear();
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate(&self, item: &NSMenuItem) -> bool {
            let m = self.ivars().model.borrow();
            match item.action() {
                Some(a) if a == sel!(undoPalette:) => m.can_undo && !m.busy,
                Some(a) if a == sel!(restoreOriginals:) => m.can_restore && !m.busy,
                Some(a) if a == sel!(toggleLogin:) => {
                    let on = setup::opens_at_login();
                    item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
                    setup::bundle().is_some()
                }
                Some(a) if a == sel!(applyPalette:) => self.ui().apply.isEnabled(),
                Some(a) if a == sel!(nextPalette:) || a == sel!(previousPalette:) => m.colors.is_some(),
                Some(a) if a == sel!(allOn:) || a == sel!(allOff:) => !m.busy,
                _ => true,
            }
        }
    }
);

thread_local! {
    static APP: OnceCell<Retained<App>> = const { OnceCell::new() };
}

fn with_app(f: impl FnOnce(&App)) {
    APP.with(|a| {
        if let Some(app) = a.get() {
            f(app);
        }
    });
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let ns = NSApplication::sharedApplication(mtm);
    ns.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let app: Retained<App> = unsafe { msg_send![super(App::alloc(mtm).set_ivars(Ivars::default())), init] };
    ns.setDelegate(Some(ProtocolObject::from_ref(&*app)));
    ns.setMainMenu(Some(&menu(&app, mtm)));
    APP.with(|a| a.set(app).ok());
    ns.run();
}

fn menu(app: &App, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let add = |title: &str, items: &[(&str, objc2::runtime::Sel, &str, bool)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (name, action, key, ours) in items {
            if name.is_empty() {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
                continue;
            }
            let item = unsafe {
                menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(name),
                    Some(*action),
                    &NSString::from_str(key),
                )
            };
            if *ours {
                unsafe { item.setTarget(Some(app)) };
            }
        }
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    };
    let none = sel!(self);
    add(
        "Undertone",
        &[
            ("About Undertone", sel!(orderFrontStandardAboutPanel:), "", false),
            ("", none, "", false),
            ("Open at Login", sel!(toggleLogin:), "", true),
            ("Restore Original Setup…", sel!(restoreOriginals:), "", true),
            ("", none, "", false),
            ("Hide Undertone", sel!(hide:), "h", false),
            ("Quit Undertone", sel!(terminate:), "q", false),
        ],
    );
    add(
        "File",
        &[
            ("Choose Image…", sel!(chooseImage:), "o", true),
            ("Use Wallpaper", sel!(useWallpaper:), "", true),
            ("", none, "", false),
            ("Close Window", sel!(performClose:), "w", false),
        ],
    );
    // For typing in the window that opens to choose a picture.
    add(
        "Edit",
        &[
            ("Cut", sel!(cut:), "x", false),
            ("Copy", sel!(copy:), "c", false),
            ("Paste", sel!(paste:), "v", false),
            ("Select All", sel!(selectAll:), "a", false),
        ],
    );
    add(
        "Palette",
        &[
            ("Apply", sel!(applyPalette:), "", true),
            ("Undo", sel!(undoPalette:), "z", true),
            ("", none, "", false),
            ("Next Palette", sel!(nextPalette:), "]", true),
            ("Previous Palette", sel!(previousPalette:), "[", true),
            ("", none, "", false),
            ("Switch Everything On", sel!(allOn:), "", true),
            ("Switch Everything Off", sel!(allOff:), "", true),
        ],
    );
    add(
        "Window",
        &[("Minimize", sel!(performMiniaturize:), "m", false), ("Zoom", sel!(performZoom:), "", false)],
    );
    add(
        "Help",
        &[
            ("How Undertone Works", sel!(showWelcome:), "?", true),
            ("", none, "", false),
            ("Undertone on GitHub", sel!(openProject:), "", true),
            ("Report a Problem…", sel!(reportProblem:), "", true),
        ],
    );
    bar
}

/// Opens a web page in the person's browser. Undertone itself never goes online.
fn open_page(page: &str) {
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(page)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

fn label(s: &str, size: f64, weight: f64, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let l = NSTextField::wrappingLabelWithString(&NSString::from_str(s), mtm);
    l.setSelectable(false);
    l.setFont(Some(&font(size, weight)));
    l
}

fn done(status: Result<Status>) {
    with_app(|app| app.finished(status));
}

fn loaded(number: u32, picture: Result<Loaded>) {
    with_app(|app| app.got_picture(number, picture));
}

impl App {
    fn ui(&self) -> &Ui {
        self.ivars().ui.get().expect("the window is built first")
    }

    fn send(&self, job: Job) -> bool {
        self.ivars().jobs.get().is_some_and(|jobs| jobs.send(job).is_ok())
    }

    /// What the switches ask for.
    fn wanted(&self) -> Vec<&'static str> {
        let m = self.ivars().model.borrow();
        let rows = self.ivars().rows.borrow();
        rows.iter().filter(|r| r.item.ready && !m.off.contains(r.item.id)).map(|r| r.item.id).collect()
    }

    /// Losing these only means the window starts with its usual choices next time.
    fn remember(&self) {
        let m = self.ivars().model.borrow();
        let style = m.style.unwrap_or(Style::Faithful).name();
        let _ = prefs::set(&bundle(), "Palette", Some(&style.into()));
        let _ = prefs::set(&bundle(), "Look", Some(&(m.look as i64).into()));
        let _ = prefs::set(&bundle(), "FollowWallpaper", Some(&m.follow.into()));
    }

    /// Applies a new wallpaper's colors by itself. Nobody may be watching, so it never closes an
    /// app: those say in the list that they are waiting.
    fn follow(&self) {
        {
            let mut m = self.ivars().model.borrow_mut();
            if !m.changed || m.busy {
                return;
            }
            m.changed = false;
            if !m.follow || m.colors.is_none() {
                return;
            }
        }
        let ids = self.wanted();
        if let (Some(choice), false) = (self.choice(), ids.is_empty()) {
            self.start("Following your wallpaper…", Job::Apply(Box::new(choice), ids, Vec::new()));
        }
    }

    fn start(&self, message: &str, job: Job) {
        {
            let mut m = self.ivars().model.borrow_mut();
            if m.busy {
                return;
            }
            m.busy = true;
            m.message = message.into();
        }
        if !self.send(job) {
            let mut m = self.ivars().model.borrow_mut();
            m.busy = false;
            m.message = "Undertone couldn't start its work. Quit and open it again.".into();
        }
        self.refresh_controls();
        self.layout();
    }

    fn alert(&self, title: &str, text: &str, buttons: &[&str]) -> NSModalResponse {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(text));
        for b in buttons {
            alert.addButtonWithTitle(&NSString::from_str(b));
        }
        alert.runModal()
    }

    /// Offers to move a fresh download into Applications. True when the moved copy takes over.
    fn offer_move(&self) -> bool {
        let Some(app) = setup::bundle().filter(|app| setup::misplaced(app)) else { return false };
        let ns = NSApplication::sharedApplication(self.mtm());
        ns.activate();
        let answer = self.alert(
            "Move Undertone to your Applications folder?",
            "It works best from there, and you can find it again later. If an older copy is there, it goes to the Trash.",
            &["Move and Open", "Not Now"],
        );
        if answer != NSAlertFirstButtonReturn {
            return false;
        }
        match setup::install_for_person(&app) {
            Ok(moved) if setup::open_after_quit(&moved) => {
                ns.terminate(None);
                true
            }
            Ok(_) => false,
            Err(why) => {
                let text = format!("Drag Undertone into Applications yourself instead. ({why})");
                self.alert("Undertone couldn't be moved", &text, &["OK"]);
                false
            }
        }
    }

    fn show_welcome(&self) {
        let ui = self.ui();
        ui.window.makeKeyAndOrderFront(None);
        if ui.window.attachedSheet().is_some() {
            return;
        }
        let palette = self.ivars().model.borrow().shown.clone();
        if let Some(p) = palette {
            let sheet = welcome::sheet(&p, self, self.mtm());
            sheet.setAppearance(ui.window.appearance().as_deref());
            ui.window.beginSheet_completionHandler(&sheet, None);
        }
    }

    fn welcome_once(&self) {
        if matches!(prefs::get(&bundle(), "Welcomed"), Ok(Some(_))) {
            return;
        }
        let _ = prefs::set(&bundle(), "Welcomed", Some(&true.into()));
        self.show_welcome();
    }

    fn set_login(&self, on: bool) {
        if let Err(why) = setup::open_at_login(on) {
            let text = format!("You can do it in System Settings, General, Login Items. ({why})");
            self.alert("macOS didn't accept that", &text, &["OK"]);
        }
    }

    fn switch_all(&self, on: bool) {
        {
            let mut m = self.ivars().model.borrow_mut();
            for row in self.ivars().rows.borrow().iter().filter(|r| r.item.ready) {
                if on {
                    m.off.remove(row.item.id);
                } else {
                    m.off.insert(row.item.id.into());
                }
            }
        }
        self.remember_switches();
        self.clear_message();
    }

    fn remember_switches(&self) {
        let m = self.ivars().model.borrow();
        let list = m.off.iter().map(|s| plist::Value::from(s.as_str())).collect();
        // Losing this only means the switch starts on again next time.
        let _ = prefs::set(&bundle(), "SwitchedOff", Some(&plist::Value::Array(list)));
    }

    fn show(&self) {
        self.build();
        self.ui().window.makeKeyAndOrderFront(None);
        NSApplication::sharedApplication(self.mtm()).activate();
    }

    /// Makes the window, without showing it.
    fn build(&self) {
        if self.ivars().ui.get().is_some() {
            return;
        }
        let mtm = self.mtm();
        // Reading the wallpaper and looking for apps go on while the window is made. Their results
        // come back on this thread, so not before it is done.
        self.ivars().model.borrow_mut().displays = wallpaper::displays(mtm);
        self.load_wallpaper();
        let _ = self.ivars().jobs.set(worker::start(done));
        self.send(Job::Refresh);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, 1120.0, 720.0),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("Undertone"));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setContentMinSize(NSSize::new(880.0, 580.0));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        // Rows arrive later, and must be reachable with Tab too.
        window.setAutorecalculatesKeyViewLoop(true);

        let button = |title: &str, action| unsafe {
            NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(self), Some(action), mtm)
        };
        let root = Plain::new(mtm);
        let (stage, deck, panel, help, list) =
            (Stage::new(mtm), Plain::new(mtm), Plain::new(mtm), Plain::new(mtm), Plain::new(mtm));
        let chips: Vec<_> = (0..Style::ALL.len())
            .map(|i| {
                let chip = Chip::new(mtm);
                chip.setTag(i as isize);
                unsafe {
                    chip.setTarget(Some(self));
                    chip.setAction(Some(sel!(pickPalette:)));
                }
                deck.addSubview(&chip);
                chip
            })
            .collect();
        let titles = ["Light", "Dark", "Auto"].map(NSString::from_str);
        let look = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &NSArray::from_retained_slice(&titles),
                NSSegmentSwitchTracking::SelectOne,
                Some(self),
                Some(sel!(pickLook:)),
                mtm,
            )
        };
        look.setAccessibilityLabel(Some(&NSString::from_str("Light or dark")));
        look.setSegmentDistribution(NSSegmentDistribution::FillEqually);
        look.setToolTip_forSegment(
            Some(&NSString::from_str("Keeps your Mac's current light or dark setting")),
            2,
        );
        let source = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            rect(0.0, 0.0, 10.0, 10.0),
            false,
        );
        unsafe {
            source.setTarget(Some(self));
            source.setAction(Some(sel!(pickSource:)));
        }
        source.setAccessibilityLabel(Some(&NSString::from_str("Picture to use")));
        let dots: Vec<_> = (0..5)
            .map(|i| {
                let dot = Dot::new(mtm);
                dot.setTag(i);
                unsafe {
                    dot.setTarget(Some(self));
                    dot.setAction(Some(sel!(pickMain:)));
                }
                panel.addSubview(&dot);
                dot
            })
            .collect();
        let dots_label = label("Main color", 13.0, 0.0, mtm);
        let follow = NSSwitch::new(mtm);
        follow.setControlSize(NSControlSize::Mini);
        follow.setAccessibilityLabel(Some(&NSString::from_str("Follow the wallpaper")));
        unsafe {
            follow.setTarget(Some(self));
            follow.setAction(Some(sel!(toggleFollow:)));
        }
        let follow_label = label("Follow the wallpaper", 13.0, 0.0, mtm);
        let follow_note = label("Applies this palette when it changes", 11.0, 0.0, mtm);
        for v in [&*dots_label as &NSView, &follow_label, &follow_note, &follow] {
            panel.addSubview(v);
        }
        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        scroll.setDocumentView(Some(&list));
        let apply = MainButton::new(mtm);
        unsafe {
            apply.setTarget(Some(self));
            apply.setAction(Some(sel!(applyPalette:)));
        }
        apply.setKeyEquivalent(&NSString::from_str("\r"));
        let undo = button("Undo", sel!(undoPalette:));
        undo.setControlSize(NSControlSize::Large);
        let status = label("", 11.0, 0.0, mtm);
        for v in [&*look as &NSView, &source, &scroll, &status, &apply, &undo] {
            panel.addSubview(v);
        }
        let choose = button("Choose an Image…", sel!(chooseImage:));
        let (help_title, help_text) = (label("", 19.0, 0.3, mtm), label("", 13.0, 0.0, mtm));
        for v in [&*help_title as &NSView, &help_text, &choose] {
            help.addSubview(v);
        }
        for v in [&*stage as &NSView, &deck, &panel, &help] {
            root.addSubview(v);
        }
        help.setHidden(true);
        window.setContentView(Some(&root));

        {
            let mut m = self.ivars().model.borrow_mut();
            m.look = 2;
            m.style = Some(Style::Faithful);
            m.was_dark = system_is_dark();
            if let Ok(Some(plist::Value::Array(off))) = prefs::get(&bundle(), "SwitchedOff") {
                m.off = off.into_iter().filter_map(|v| v.into_string()).collect();
            }
            if let Ok(Some(name)) = prefs::get(&bundle(), "Palette") {
                m.style = Style::ALL.into_iter().find(|s| Some(s.name()) == name.as_string()).or(m.style);
            }
            if let Ok(Some(saved)) = prefs::get(&bundle(), "Look") {
                m.look = saved.as_signed_integer().filter(|l| (0..3).contains(l)).unwrap_or(2) as isize;
            }
            if let Ok(Some(on)) = prefs::get(&bundle(), "FollowWallpaper") {
                m.follow = on.as_boolean().unwrap_or(false);
            }
            look.setSelectedSegment(m.look);
            follow.setState(if m.follow { NSControlStateValueOn } else { NSControlStateValueOff });
        }
        let ui = Ui {
            window,
            root,
            stage,
            deck,
            chips,
            panel,
            look,
            source,
            dots,
            dots_label,
            follow,
            follow_label,
            follow_note,
            scroll,
            list,
            status,
            apply,
            undo,
            help,
            help_title,
            help_text,
            choose,
        };
        let _ = self.ivars().ui.set(ui);
        self.fill_sources();
        self.wear();
        self.layout();
        let ui = self.ui();
        ui.window.center();
        ui.window.setFrameAutosaveName(&NSString::from_str("Main"));
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                3.0,
                self,
                sel!(tick:),
                None,
                true,
            );
        }
    }

    /// The open apps among these that have to close first.
    fn open_apps(&self, wanted: impl Fn(&str) -> bool) -> Vec<OpenApp> {
        let rows = self.ivars().rows.borrow();
        rows.iter().filter(|r| wanted(r.item.id)).filter_map(|r| r.item.open).collect()
    }

    /// Returns the apps if the person agrees to close them. Empty means go on without them, and
    /// `None` means stop.
    fn ask_to_close(&self, open: Vec<OpenApp>) -> Option<Vec<OpenApp>> {
        if self.ivars().model.borrow().busy {
            return None;
        }
        if open.is_empty() {
            return Some(open);
        }
        let names = list_names(&open.iter().map(|a| a.name).collect::<Vec<_>>());
        let mut text = String::from("Their colors can only change while they're closed.");
        if open.len() == 1 {
            text = "Its colors can only change while it's closed.".into();
        }
        if open.iter().any(|a| !a.reopen_with.is_empty()) {
            text += " Your browser tabs come back. Private windows and unsent forms don't.";
        }
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(&format!("Close and reopen {names}?")));
        alert.setInformativeText(&NSString::from_str(&text));
        alert.addButtonWithTitle(&NSString::from_str("Close and Reopen"));
        alert.addButtonWithTitle(&NSString::from_str("Skip for Now"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        match alert.runModal() {
            r if r == NSAlertFirstButtonReturn => Some(open),
            r if r == NSAlertSecondButtonReturn => Some(Vec::new()),
            _ => None,
        }
    }

    // ---- choices

    fn dark(&self) -> bool {
        match self.ivars().model.borrow().look {
            0 => false,
            1 => true,
            _ => system_is_dark(),
        }
    }

    fn palette(&self, style: Style) -> Option<Palette> {
        let look = if self.dark() { Look::Dark } else { Look::Light };
        self.ivars().model.borrow().colors.as_ref().map(|c| generate(c, style, look))
    }

    fn choice(&self) -> Option<Choice> {
        let look = if self.dark() { Look::Dark } else { Look::Light };
        let m = self.ivars().model.borrow();
        let (colors, style) = (m.colors.as_ref()?, m.style?);
        Some(Choice {
            light: generate(colors, style, Look::Light),
            dark: generate(colors, style, Look::Dark),
            look,
            auto: m.look == 2,
        })
    }

    fn step(&self, by: usize) {
        {
            let mut m = self.ivars().model.borrow_mut();
            let now = Style::ALL.iter().position(|s| Some(*s) == m.style).unwrap_or(0);
            m.style = Some(Style::ALL[(now + by) % Style::ALL.len()]);
        }
        self.chosen();
    }

    /// Shows a new choice. What the last Apply did is old news then.
    fn chosen(&self) {
        self.remember();
        self.clear_message();
        self.animate();
    }

    fn clear_message(&self) {
        {
            let mut m = self.ivars().model.borrow_mut();
            if !m.busy {
                m.message.clear();
            }
        }
        self.refresh_controls();
        self.layout();
    }

    // ---- picture

    fn ask_for_image(&self) {
        let open = NSOpenPanel::openPanel(self.mtm());
        // Picking a locked wallpaper here also lets Undertone read it, so start beside it.
        let locked = {
            let m = self.ivars().model.borrow();
            match &m.source {
                Some(Source::Display(d)) if m.problem.as_deref() == Some(wallpaper::PRIVATE) => {
                    Some(d.clone())
                }
                _ => None,
            }
        };
        let folder = locked.as_ref().and_then(|d| d.file()?.parent());
        if let Some(folder) = folder {
            let folder = NSString::from_str(&folder.to_string_lossy());
            open.setDirectoryURL(Some(&NSURL::fileURLWithPath(&folder)));
        }
        let message = if locked.is_some() {
            "Choose your wallpaper here, or any other picture"
        } else {
            "Choose a picture to make palettes from"
        };
        open.setMessage(Some(&NSString::from_str(message)));
        #[allow(deprecated)]
        open.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str("public.image")])));
        let path = (open.runModal() == NSModalResponseOK).then(|| open.URL()?.path()).flatten();
        let Some(path) = path.map(|p| PathBuf::from(p.to_string())) else {
            return self.fill_sources();
        };
        match locked.filter(|d| d.file() == Some(&path)) {
            Some(display) => self.load(Source::Display(display)),
            None => self.load(Source::File(path)),
        }
    }

    fn load_wallpaper(&self) {
        let first = self.ivars().model.borrow().displays.first().cloned();
        if let Some(d) = first {
            self.load(Source::Display(d));
        }
    }

    fn load(&self, source: Source) {
        let number = {
            let mut m = self.ivars().model.borrow_mut();
            m.source = Some(source.clone());
            m.request += 1;
            // Whatever was waiting to be applied is no longer what the window shows.
            (m.changed, m.new_wallpaper) = (false, None);
            m.request
        };
        // The first picture starts loading before there is a window.
        if self.ivars().ui.get().is_some() {
            self.fill_sources();
        }
        worker::load(source, number, loaded);
    }

    fn got_picture(&self, number: u32, loaded: Result<Loaded>) {
        {
            let mut m = self.ivars().model.borrow_mut();
            if number != m.request {
                return;
            }
            if !m.busy {
                m.notes.clear();
                m.message.clear();
            }
            m.main = None;
            m.changed = m.new_wallpaper.take() == Some(number);
            m.picture = loaded.as_ref().ok().and_then(|l| l.colors.clone());
            m.colors = m.picture.clone();
            match &loaded {
                Ok(_) => {
                    m.problem = m.colors.is_none().then(|| "That picture is empty".into());
                }
                Err(why) => m.problem = Some(why.clone()),
            }
        }
        self.ui().stage.set_picture(loaded.as_ref().ok().map(|l| &l.picture));
        self.refresh_controls();
        self.layout();
        self.animate();
        self.follow();
    }

    /// Notices a new wallpaper, a display that came or went, and a switch between light and dark.
    fn check_wallpaper(&self) {
        let displays = wallpaper::displays(self.mtm());
        let dark = system_is_dark();
        let (reload, look, moved) = {
            let mut m = self.ivars().model.borrow_mut();
            let look = std::mem::replace(&mut m.was_dark, dark) != dark;
            let moved = std::mem::replace(&mut m.displays, displays) != m.displays;
            let reload = match &m.source {
                Some(Source::Display(old)) => match m.displays.iter().find(|n| n.id == old.id) {
                    Some(same) if (&same.wallpaper, same.changed) == (&old.wallpaper, old.changed) => None,
                    Some(same) => Some((same.clone(), true)),
                    // That display is gone.
                    None => m.displays.first().cloned().map(|d| (d, false)),
                },
                _ => None,
            };
            (reload, look, moved)
        };
        if let Some((display, new_wallpaper)) = reload {
            self.load(Source::Display(display));
            if new_wallpaper {
                let mut m = self.ivars().model.borrow_mut();
                m.new_wallpaper = Some(m.request);
            }
            return;
        }
        if moved {
            self.fill_sources();
        }
        if look {
            self.animate();
        }
    }

    fn fill_sources(&self) {
        let ui = self.ui();
        let m = self.ivars().model.borrow();
        ui.source.removeAllItems();
        let mut selected = 0;
        for (i, d) in m.displays.iter().enumerate() {
            let name =
                if m.displays.len() == 1 { "Wallpaper".into() } else { format!("Wallpaper on {}", d.name) };
            ui.source.addItemWithTitle(&NSString::from_str(&name));
            if matches!(&m.source, Some(Source::Display(s)) if s.id == d.id) {
                selected = i;
            }
        }
        if let Some(Source::File(path)) = &m.source {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            ui.source.addItemWithTitle(&NSString::from_str(&name));
            selected = m.displays.len();
        }
        ui.source.addItemWithTitle(&NSString::from_str("Choose an Image…"));
        ui.source.selectItemAtIndex(selected as isize);
    }

    // ---- results

    fn finished(&self, status: Result<Status>) {
        let mut look_at = None;
        {
            let mut m = self.ivars().model.borrow_mut();
            if !matches!(&status, Ok(s) if !s.worked) {
                m.busy = false;
            }
            match status {
                Err(why) => m.message = why,
                Ok(status) => {
                    (m.can_undo, m.can_restore) = (status.can_undo, status.can_restore);
                    (m.undo, m.restore) = (status.undo, status.restore);
                    match status.reports {
                        Some(Ok(reports)) => {
                            m.message = summary(&reports, status.back);
                            look_at = reports.iter().find(|r| needs_a_look(r)).map(|r| r.name.clone());
                            m.notes = reports.into_iter().map(|r| (r.name, (r.outcome, r.note))).collect();
                        }
                        Some(Err(why)) => m.message = why,
                        // An app that was closed since has nothing left to wait for.
                        None => m.notes.retain(|name, (outcome, _)| {
                            *outcome != Outcome::NeedsYou
                                || status.items.iter().any(|i| i.name == *name && i.open.is_some())
                        }),
                    }
                    drop(m);
                    self.fill_rows(status.items);
                }
            }
        }
        self.wear();
        self.layout();
        if let Some(name) = look_at {
            self.show_row(&name);
        }
        let quit = {
            let m = self.ivars().model.borrow();
            m.quitting && !m.busy
        };
        if quit {
            return NSApplication::sharedApplication(self.mtm()).replyToApplicationShouldTerminate(true);
        }
        self.follow();
    }

    /// Scrolls the list so the note under this app can be read.
    fn show_row(&self, name: &str) {
        let rows = self.ivars().rows.borrow();
        if let Some(row) = rows.iter().find(|r| r.item.name == name) {
            let (top, note) = (row.name.frame(), row.note.frame());
            let end = note.origin.y + note.size.height;
            let area = rect(0.0, top.origin.y - 8.0, PANEL, end - top.origin.y + 16.0);
            self.ui().list.scrollRectToVisible(area);
        }
    }

    fn fill_rows(&self, items: Vec<Item>) {
        let same = {
            let mut rows = self.ivars().rows.borrow_mut();
            let same = rows.iter().map(|r| r.item.id).eq(items.iter().map(|i| i.id));
            if same {
                for (row, item) in rows.iter_mut().zip(&items) {
                    row.item = item.clone();
                }
            }
            same
        };
        if same {
            return;
        }
        let mtm = self.mtm();
        let ui = self.ui();
        for view in ui.list.subviews().iter() {
            view.removeFromSuperview();
        }
        let heads: Vec<_> = ["Your Mac", "Your apps"].map(|h| label(h, 12.0, 0.3, mtm)).into();
        for h in &heads {
            ui.list.addSubview(h);
        }
        let rows = items.into_iter().enumerate().map(|(i, item)| {
            let switch = NSSwitch::new(mtm);
            switch.setControlSize(NSControlSize::Mini);
            switch.setTag(i as isize);
            switch.setAccessibilityLabel(Some(&NSString::from_str(item.name)));
            unsafe {
                switch.setTarget(Some(self));
                switch.setAction(Some(sel!(toggle:)));
            }
            let allow = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str("Allow…"),
                    Some(self),
                    Some(sel!(allowAccess:)),
                    mtm,
                )
            };
            allow.setControlSize(NSControlSize::Small);
            allow.setTag(i as isize);
            allow.setAccessibilityLabel(Some(&NSString::from_str(&format!("Allow {}", item.name))));
            let (name, note) = (label(item.name, 13.0, 0.0, mtm), label("", 11.0, 0.0, mtm));
            let row = Row { name, note, switch, allow, item };
            for v in [&*row.name as &NSView, &row.note, &row.switch, &row.allow] {
                ui.list.addSubview(v);
            }
            row
        });
        *self.ivars().rows.borrow_mut() = rows.collect();
        *self.ivars().heads.borrow_mut() = heads;
    }

    // ---- appearance

    /// Moves smoothly from the colors on screen to the chosen ones.
    fn animate(&self) {
        let still = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        {
            let mut m = self.ivars().model.borrow_mut();
            m.from = m.shown.clone();
            m.frame = if still || m.from.is_none() { FRAMES } else { 0 };
        }
        if still {
            return self.wear();
        }
        if !self.ivars().animating.replace(true) {
            let timer = unsafe {
                NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                    1.0 / 60.0,
                    self,
                    sel!(frame:),
                    None,
                    true,
                )
            };
            unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        }
    }

    /// Dresses the window in the current palette.
    fn wear(&self) {
        let ui = self.ui();
        let style = self.ivars().model.borrow().style.unwrap_or(Style::Faithful);
        let has_colors = self.ivars().model.borrow().colors.is_some();
        let look = if self.dark() { Look::Dark } else { Look::Light };
        let target = self.palette(style).unwrap_or_else(|| generate(&neutral(), Style::Faithful, look));
        let p = {
            let mut m = self.ivars().model.borrow_mut();
            let t = f64::from(m.frame) / f64::from(FRAMES);
            let p = match &m.from {
                // Ease out: quick at first, then settling.
                Some(from) if t < 1.0 => blend(from, &target, 1.0 - (1.0 - t).powi(3)),
                _ => target,
            };
            m.shown = Some(p.clone());
            p
        };
        let name = unsafe {
            if self.dark() {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        ui.window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        ui.window.setBackgroundColor(Some(&color(p.background)));
        ui.root.paint(p.background);
        ui.deck.paint(p.background);
        ui.panel.paint(p.surface);
        ui.help.paint(p.background);
        ui.stage.show(p.clone());
        for (chip, s) in ui.chips.iter().zip(Style::ALL) {
            chip.setHidden(!has_colors);
            chip.setState(if s == style { NSControlStateValueOn } else { NSControlStateValueOff });
            chip.setToolTip(Some(&NSString::from_str(s.about())));
            if let Some(own) = self.palette(s) {
                chip.show(own, p.clone());
            }
        }
        ui.look.setSelectedSegmentBezelColor(Some(&color(p.accent)));
        self.refresh_controls();
    }

    fn refresh_controls(&self) {
        let ui = self.ui();
        let m = self.ivars().model.borrow();
        let Some(p) = &m.shown else { return };
        for h in self.ivars().heads.borrow().iter() {
            h.setTextColor(Some(&color(p.muted)));
        }
        let choices = m.picture.as_ref().map(|c| c.choices()).unwrap_or_default();
        let several = choices.len() > 1;
        // Until one is picked, mark the color this palette happens to use.
        let main = m.main.unwrap_or_else(|| {
            let used = m.colors.as_ref().zip(m.style).map(|(c, s)| generate(c, s, p.look).accent.oklch().h);
            let off = |hue: f64| ((hue - used.unwrap_or(0.0) + 540.0).rem_euclid(360.0) - 180.0).abs();
            (0..choices.len()).min_by(|a, b| off(choices[*a].h).total_cmp(&off(choices[*b].h))).unwrap_or(0)
        });
        ui.dots_label.setHidden(!several);
        ui.dots_label.setTextColor(Some(&color(p.text)));
        for (i, dot) in ui.dots.iter().enumerate() {
            dot.setHidden(!several || i >= choices.len());
            dot.setState(if i == main { NSControlStateValueOn } else { NSControlStateValueOff });
            if let Some(own) = choices.get(i) {
                dot.show(own.rgb(), p.text);
                let name = NSString::from_str(&format!("Main color {}", hue_name(own.h)));
                dot.setTitle(&name);
                dot.setToolTip(Some(&name));
            }
        }
        ui.follow_label.setTextColor(Some(&color(p.text)));
        // A picture never changes, so with one there is nothing to follow.
        ui.follow_note.setStringValue(&NSString::from_str(match &m.source {
            Some(Source::File(_)) if m.follow => "Paused while you use your own picture",
            _ => "Applies this palette when it changes",
        }));
        ui.follow_note.setTextColor(Some(&color(p.muted)));
        let mut active = 0;
        for row in self.ivars().rows.borrow().iter() {
            let on = row.item.ready && !m.off.contains(row.item.id);
            active += usize::from(on);
            row.switch.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
            row.switch.setEnabled(row.item.ready && !m.busy);
            row.switch.setHidden(row.item.locked);
            row.allow.setHidden(!row.item.locked);
            row.name.setTextColor(Some(&color(if on { p.text } else { p.muted })));
            let quiet = (p.muted, row.item.note.clone());
            let (c, note) = match m.notes.get(row.item.name) {
                Some((Outcome::Done, n)) if !n.is_empty() => (p.info, n.clone()),
                Some((Outcome::Done, _)) | None => quiet,
                Some((Outcome::Failed, n)) => (p.error, n.clone()),
                Some((_, n)) => (p.warning, n.clone()),
            };
            row.note.setStringValue(&NSString::from_str(&note));
            row.note.setTextColor(Some(&color(c)));
        }
        // With nothing to report, say what the chosen palette is like.
        let about = match m.style.filter(|_| m.colors.is_some()) {
            Some(_) if active == 0 => "Switch something on to apply it.",
            Some(s) => s.about(),
            None => "",
        };
        let quiet = m.message.is_empty();
        ui.status.setStringValue(&NSString::from_str(if quiet { about } else { &m.message }));
        ui.status.setTextColor(Some(&color(if quiet { p.muted } else { p.text })));
        let ready = m.colors.is_some() && !m.busy && active > 0;
        ui.apply.setEnabled(ready);
        ui.apply.show(&m.style.map_or("Apply".into(), |s| format!("Apply {}", s.name())), p.clone());
        ui.undo.setEnabled(m.can_undo && !m.busy);

        ui.help.setHidden(m.problem.is_none());
        if let Some(why) = &m.problem {
            let private = why == wallpaper::PRIVATE;
            let more = if private {
                "macOS protects the folder it is stored in. Choose the picture yourself and Undertone can use it. The window that opens starts in the right folder."
            } else {
                "Choose a picture to take colors from. You can switch back with the menu on the right."
            };
            ui.help_title.setStringValue(&NSString::from_str(why));
            ui.help_text.setStringValue(&NSString::from_str(more));
            ui.choose.setTitle(&NSString::from_str(if private {
                "Choose Your Wallpaper…"
            } else {
                "Choose an Image…"
            }));
            ui.help_title.setTextColor(Some(&color(p.text)));
            ui.help_text.setTextColor(Some(&color(p.muted)));
        }
    }

    // ---- layout

    fn layout(&self) {
        let ui = self.ui();
        let size = ui.root.bounds().size;
        let (w, h) = (size.width, size.height);
        let left = w - PANEL;
        ui.stage.setFrame(rect(0.0, 0.0, left, h - DECK));
        ui.help.setFrame(rect(0.0, 0.0, left, h));
        ui.deck.setFrame(rect(0.0, h - DECK, left, DECK));
        ui.panel.setFrame(rect(left, 0.0, PANEL, h));

        let gap = 6.0;
        let each = (left - 40.0 - gap * 4.0) / 5.0;
        for (i, chip) in ui.chips.iter().enumerate() {
            chip.setFrame(rect(20.0 + i as f64 * (each + gap), 14.0, each, DECK - 28.0));
        }

        let inner = PANEL - 40.0;
        ui.look.setFrame(rect(20.0, 20.0, inner, 26.0));
        ui.source.setFrame(rect(20.0, 56.0, inner, 26.0));
        let shown = ui.dots.iter().filter(|d| !d.isHidden()).count();
        ui.dots_label.setFrame(rect(18.0, 95.0, 120.0, 18.0));
        for (i, dot) in ui.dots.iter().enumerate() {
            let x = PANEL - 16.0 - 28.0 * (shown.max(i + 1) - i) as f64;
            dot.setFrame(rect(x, 92.0, 24.0, 24.0));
        }
        let mut top = if shown > 0 { 126.0 } else { 94.0 };
        ui.follow_label.setFrame(rect(18.0, top, inner - 48.0, 18.0));
        ui.follow_note.setFrame(rect(18.0, top + 17.0, inner - 44.0, 14.0));
        ui.follow.setFrame(rect(PANEL - 54.0, top + 6.0, 34.0, 20.0));
        top += 44.0;
        let foot = h - 58.0;
        ui.undo.setFrame(rect(20.0, foot, 84.0, 34.0));
        ui.apply.setFrame(rect(112.0, foot, PANEL - 132.0, 34.0));
        let message = ui.status.sizeThatFits(NSSize::new(inner, 100.0)).height.min(64.0);
        let empty = ui.status.stringValue().is_empty();
        let list_end = if empty { foot - 12.0 } else { foot - 18.0 - message };
        ui.status.setFrame(rect(20.0, list_end + 8.0, inner, message));
        ui.scroll.setFrame(rect(0.0, top, PANEL, list_end - top));

        let mut y = 4.0;
        let mut group = None;
        let heads = self.ivars().heads.borrow();
        for h in heads.iter() {
            h.setHidden(true);
        }
        for row in self.ivars().rows.borrow().iter() {
            if group != Some(row.item.group) {
                y += if group.is_some() { 14.0 } else { 0.0 };
                group = Some(row.item.group);
                let head = &heads[usize::from(row.item.group == Group::Apps)];
                head.setHidden(false);
                head.setFrame(rect(18.0, y, inner, 18.0));
                y += 24.0;
            }
            let note = row.note.sizeThatFits(NSSize::new(inner - 48.0, 60.0)).height.clamp(14.0, 44.0);
            row.name.setFrame(rect(18.0, y, inner - 48.0, 18.0));
            row.note.setFrame(rect(18.0, y + 17.0, inner - 48.0, note));
            row.switch.setFrame(rect(PANEL - 54.0, y + 6.0, 34.0, 20.0));
            row.allow.setFrame(rect(PANEL - 84.0, y + 5.0, 66.0, 22.0));
            y += 17.0 + note + 9.0;
        }
        ui.list.setFrame(rect(0.0, 0.0, PANEL, y + 6.0));

        let text = (left - 120.0).min(440.0);
        let x = (left - text) / 2.0;
        let top = h * 0.34;
        let title = ui.help_title.sizeThatFits(NSSize::new(text, 100.0)).height;
        let body = ui.help_text.sizeThatFits(NSSize::new(text, 200.0)).height;
        ui.help_title.setFrame(rect(x, top, text, title));
        ui.help_text.setFrame(rect(x, top + title + 8.0, text, body));
        let y = top + title + body + 26.0;
        ui.choose.setFrame(rect(x - 4.0, y, 180.0, 30.0));
    }
}

/// An app may ask something before it closes, so say what is being waited for.
fn doing(what: &str, open: &[OpenApp]) -> String {
    if open.is_empty() {
        return what.into();
    }
    let names = short_list(&open.iter().map(|a| a.name).collect::<Vec<_>>());
    format!("{what} {names} will close and open again. If one asks you something, answer it there.")
}

fn list_names(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).into(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Short enough for the space above the buttons, however many apps there are.
fn short_list(names: &[&str]) -> String {
    match names {
        [first, second, rest @ ..] if rest.len() > 1 => {
            format!("{first}, {second} and {} more", rest.len())
        }
        _ => list_names(names),
    }
}

/// Whether the person should read this app's note in the list.
fn needs_a_look(r: &Report) -> bool {
    r.outcome != Outcome::Done || !r.note.is_empty()
}

fn summary(reports: &[Report], back: bool) -> String {
    if reports.is_empty() {
        return "Nothing had to change.".into();
    }
    let names = |test: &dyn Fn(&Report) -> bool| -> Vec<&str> {
        reports.iter().filter(|r| test(r)).map(|r| r.name.as_str()).collect()
    };
    let is = |o: Outcome| names(&move |r: &Report| r.outcome == o);
    let done = is(Outcome::Done).len();
    let mut out = format!("{done} of {} {}.", reports.len(), if back { "put back" } else { "changed" });
    for (text, names) in [
        ("Failed and stayed as before:", is(Outcome::Failed)),
        ("Still to do:", is(Outcome::NeedsYou)),
        ("Left alone because you changed them:", is(Outcome::KeptYours)),
        ("See the note under", names(&|r| r.outcome == Outcome::Done && !r.note.is_empty())),
    ] {
        if !names.is_empty() {
            out += &format!(" {text} {}.", short_list(&names));
        }
    }
    out
}

fn hue_name(hue: f64) -> &'static str {
    match hue.rem_euclid(360.0) as u32 {
        0..=9 | 340.. => "pink",
        10..=39 => "red",
        40..=74 => "orange",
        75..=114 => "yellow",
        115..=164 => "green",
        165..=224 => "teal",
        225..=279 => "blue",
        _ => "purple",
    }
}

fn system_is_dark() -> bool {
    matches!(prefs::get(prefs::GLOBAL, "AppleInterfaceStyle"), Ok(Some(v)) if v.as_string() == Some("Dark"))
}

fn neutral() -> WallpaperColors {
    analyze(&[Rgb(128, 128, 128)]).expect("one pixel is enough")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_what_needs_a_look() {
        let r = |name: &str, outcome, note: &str| Report { name: name.into(), outcome, note: note.into() };
        let some = [
            r("kitty", Outcome::Done, ""),
            r("Typora", Outcome::Done, "Restart Typora to see it"),
            r("OBS", Outcome::NeedsYou, "OBS is open"),
            r("Zed", Outcome::Failed, "broken"),
        ];
        assert_eq!(
            summary(&some, false),
            "2 of 4 changed. Failed and stayed as before: Zed. Still to do: OBS. See the note under Typora."
        );
        assert_eq!(summary(&[], true), "Nothing had to change.");
        let many: Vec<_> = ["A", "B", "C", "D"].map(|n| r(n, Outcome::KeptYours, "")).into();
        assert_eq!(
            summary(&many, true),
            "0 of 4 put back. Left alone because you changed them: A, B and 2 more."
        );
    }
}
