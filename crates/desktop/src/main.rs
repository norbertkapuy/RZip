//! Native RZip front end. All AppKit handles are main-thread-only. Callbacks
//! enqueue owned inputs; a run-loop timer consumes them outside menu tracking
//! so even nested modal run loops cannot reborrow or free the active controls.
#![allow(unsafe_op_in_unsafe_fn)]
macro_rules! localized {
    ($en:literal,$hu:literal $(,$arg:expr)* $(,)?) => {
        if crate::settings::hungarian() {format!($hu $(,$arg)*)} else {format!($en $(,$arg)*)}
    };
}
mod controls;
mod errors;
mod incoming;
mod panels;
#[cfg(test)]
mod self_check;
mod settings;
use settings::tr;
mod table;
mod updates;
mod view;

use anyhow::{Context as _, Result, ensure};
use controls::*;
use engine::{Context, Entry, Format, Level, Options, Split, TooLarge};
use objc2::{
    class, msg_send,
    rc::autoreleasepool,
    runtime::{AnyObject, Bool, ClassBuilder, Sel},
    sel,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};
use zeroize::Zeroizing;

const SETTINGS: isize = 15;
const NEW: isize = 1;
const OPEN: isize = 2;
const HOME: isize = 3;
const DIR: isize = 4;
const TYPE: isize = 5;
const LOCK: isize = 6;
const SPLIT: isize = 7;
const ADVANCED: isize = 8;
const RUN: isize = 9;
const DISCLOSE: isize = 10;
const REVEAL: isize = 11;
const STOP: isize = 12;
const FILES: isize = 13;
const PRESET: isize = 14;
const PRESET_VALUES: [(&str, usize); 5] = [("100", 2), ("500", 2), ("1", 3), ("2", 3), ("4", 3)];
const EXTENSIONS: [&str; 12] = [
    "ZIP", "7z", "RAR", "TAR", "TAR.GZ", "TAR.BZ2", "TAR.XZ", "TAR.ZST", "GZ", "BZ2", "XZ", "ZST",
];

enum Event {
    Control(isize),
    NewInput(Vec<PathBuf>, bool),
    Finder(Vec<PathBuf>, String),
    Selection(usize, u64),
}
thread_local! {
    static CURRENT:Cell<Option<App>>=const{ Cell::new(None) };
    static EVENTS:RefCell<VecDeque<Event>>=const{ RefCell::new(VecDeque::new()) };
    static ACTIVE:Cell<bool>=const{Cell::new(false)};
}
fn enqueue(e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(e));
}
fn incoming_paths(paths: Vec<PathBuf>, force_create: bool) {
    enqueue(Event::NewInput(paths, force_create))
}
fn selection_changed(n: usize, b: u64) {
    enqueue(Event::Selection(n, b))
}
extern "C-unwind" fn command(_: &AnyObject, cmd: Sel, sender: Id) {
    if cmd == sel!(showLicences:) {
        unsafe { panels::licences() };
        return;
    }
    let tag = if cmd == sel!(settings:) {
        SETTINGS
    } else if cmd == sel!(home:) {
        HOME
    } else if cmd == sel!(pickCreate:) {
        NEW
    } else if cmd == sel!(pickExtract:) {
        OPEN
    } else {
        unsafe { msg_send![sender, tag] }
    };
    enqueue(Event::Control(tag))
}
extern "C-unwind" fn should_close(_: &AnyObject, _: Sel, _: Id) -> Bool {
    if ACTIVE.get() {
        enqueue(Event::Control(STOP));
        Bool::NO
    } else {
        Bool::YES
    }
}
extern "C-unwind" fn terminate(_: &AnyObject, _: Sel, _: Id) -> usize {
    if ACTIVE.get() {
        enqueue(Event::Control(STOP));
        0
    } else {
        1
    }
}
extern "C-unwind" fn last_window(_: &AnyObject, _: Sel, _: Id) -> Bool {
    Bool::YES
}
extern "C-unwind" fn pump(_: &AnyObject, _: Sel, _: Id) {
    let Some(mut app) = CURRENT.take() else {
        return;
    };
    // Modal panels may run a nested event loop, but CURRENT stays empty.
    unsafe {
        if let Some(e) = EVENTS.with_borrow_mut(VecDeque::pop_front) {
            app.handle(e)
        }
        app.tick();
    }
    CURRENT.set(Some(app))
}
unsafe fn delegate() -> Id {
    let mut builder = ClassBuilder::new(c"RZipDelegate", class!(NSObject)).expect("RZip delegate");
    let handler = command as extern "C-unwind" fn(_, _, _);
    for selector in [
        sel!(settings:),
        sel!(showLicences:),
        sel!(takeAction:),
        sel!(home:),
        sel!(pickCreate:),
        sel!(pickExtract:),
    ] {
        builder.add_method(selector, handler);
    }
    builder.add_method(sel!(tick:), pump as extern "C-unwind" fn(_, _, _));
    builder.add_method(
        sel!(windowShouldClose:),
        should_close as extern "C-unwind" fn(_, _, _) -> _,
    );
    builder.add_method(
        sel!(applicationShouldTerminate:),
        terminate as extern "C-unwind" fn(_, _, _) -> _,
    );
    builder.add_method(
        sel!(applicationShouldTerminateAfterLastWindowClosed:),
        last_window as extern "C-unwind" fn(_, _, _) -> _,
    );
    table::register(&mut builder);
    incoming::register(&mut builder);
    let cls = builder.register();
    msg_send![cls, new]
}

#[derive(Default, PartialEq, Eq)]
enum Page {
    #[default]
    Welcome,
    Pack,
    Unpack,
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Pack,
    List,
    Unpack,
    Here,
}
struct Job {
    started: std::time::Instant,
    context: Context,
    op: Operation,
    rx: mpsc::Receiver<Result<Product>>,
}
enum Product {
    Listing(Vec<Entry>),
    Wrote(PathBuf, Option<(usize, u64)>),
}
#[derive(Default)]
struct Fields {
    name: Id,
    format: Id,
    password: Id,
    confirm: Id,
    mode: Id,
    size: Id,
    preset: Id,
    unit: Id,
    level: Id,
    submit: Id,
    detail: Id,
    progress: Id,
}
#[derive(Default)]
struct App {
    window: Id,
    delegate: Id,
    fields: Fields,
    page: Page,
    job: Option<Job>,
    inputs: Vec<PathBuf>,
    dest: PathBuf,
    name: String,
    format_idx: usize,
    level_idx: usize,
    advanced: bool,
    split: bool,
    mode: usize,
    size: String,
    unit: usize,
    lock: bool,
    password: Zeroizing<String>,
    confirm: Zeroizing<String>,
    expanded: bool,
    entries: Option<Arc<Vec<Entry>>>,
    picked: usize,
    picked_bytes: u64,
    result: PathBuf,
    summary: Option<(usize, u64)>,
}
fn readable_size(n: u64) -> String {
    for (unit, factor) in [
        ("TB", 1_000_000_000_000_u64),
        ("GB", 1_000_000_000),
        ("MB", 1_000_000),
        ("kB", 1_000),
    ] {
        if n >= factor {
            let value = n as f64 / factor as f64;
            return format!(
                "{} {unit}",
                format!("{value:.1}")
                    .trim_end_matches(".0")
                    .replace('.', tr(".", ","))
            );
        }
    }
    format!("{n} B")
}
fn file_name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
fn simple_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s != "."
        && s != ".."
        && !s.contains(['/', ':', '\0'])
        && !s.chars().any(char::is_control)
}
fn size_bytes(amount: &str, unit: usize) -> Result<u64> {
    let n = amount.trim().replace(',', ".").parse::<f64>().context(tr(
        "Enter a valid part size.",
        "Adj meg érvényes részméretet.",
    ))?;
    let value = n * [1f64, 1000., 1e6, 1e9][unit];
    ensure!(
        value.is_finite() && (65536.0..=(1u64 << 50) as f64).contains(&value),
        tr(
            "Each part must be at least 65,536 bytes.",
            "A részméret legalább 65 536 bájt legyen."
        )
    );
    Ok(value.floor() as u64)
}
fn unique_folder(parent: &Path, base: &str) -> PathBuf {
    let mut name = parent.join(base);
    let mut i = 2;
    while name.symlink_metadata().is_ok() && i < 10000 {
        name = parent.join(format!("{base} {i}"));
        i += 1;
    }
    name
}
fn suggest_name(parent: &Path, base: &str, ext: &str) -> Option<String> {
    (2..=1000).map(|i| format!("{base} {i}")).find(|name| {
        parent
            .join(format!("{name}.{ext}"))
            .symlink_metadata()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    })
}
fn password_error(s: &str) -> bool {
    let lower = s.to_lowercase();
    ["jelsz", "password", "titkosít", "encrypted"]
        .iter()
        .any(|k| lower.contains(k))
}
impl App {
    fn format(&self) -> Format {
        Format::WRITABLE[self.format_idx]
    }
    fn source_name(&self) -> String {
        if self.inputs.len() == 1 {
            let path = &self.inputs[0];
            if self.format().single() || path.is_dir() {
                file_name(path)
            } else {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            }
        } else {
            let p = file_name(&self.dest);
            if p.is_empty() {
                tr("Archive", "Archívum").into()
            } else {
                p
            }
        }
    }
    unsafe fn reset(&mut self) {
        let prefs = settings::Preferences::read();
        *self = Self {
            window: self.window,
            delegate: self.delegate,
            format_idx: prefs.format,
            level_idx: prefs.level,
            mode: prefs.mode,
            size: PRESET_VALUES[prefs.part].0.into(),
            unit: PRESET_VALUES[prefs.part].1,
            ..Self::default()
        };
        table::clear();
    }
    unsafe fn load(&mut self, paths: Vec<PathBuf>, create: bool) {
        if paths.is_empty() {
            return;
        }
        self.reset();
        self.dest = paths[0].parent().unwrap_or(Path::new(".")).to_path_buf();
        self.inputs = paths;
        let p = &self.inputs[0];
        if !create && self.inputs.len() == 1 && !p.is_dir() && engine::detect(p).is_some() {
            self.page = Page::Unpack;
            self.name = engine::stem(p);
            if !simple_name(&self.name) {
                self.name = tr("Extracted", "Kibontva").into();
            }
        } else {
            self.page = Page::Pack;
            self.name = self.source_name();
        }
        self.render();
        let _: () = msg_send![self.window,makeKeyAndOrderFront:NIL];
    }
    unsafe fn collect_fields(&mut self) {
        if self.page != Page::Pack || self.job.is_some() {
            return;
        }
        let f = &self.fields;
        self.name = text(f.name);
        if self.lock {
            self.password = Zeroizing::new(text(f.password));
            self.confirm = Zeroizing::new(text(f.confirm));
        }
        if self.split {
            self.size = text(f.size);
            self.unit = index(f.unit);
            self.mode = index(f.mode);
        }
        if !f.level.is_null() {
            self.level_idx = index(f.level);
        }
    }
    unsafe fn handle(&mut self, event: Event) {
        if let Event::Selection(n, b) = event {
            if self.page == Page::Unpack && self.job.is_none() {
                self.picked = n;
                self.picked_bytes = b;
                self.refresh_selection()
            }
            return;
        }
        if let Some(job) = self.job.as_ref() {
            if matches!(event, Event::Control(STOP)) {
                job.context.cancel();
                enabled(self.fields.submit, false);
                set_text(
                    self.fields.detail,
                    tr("Cancelling…", "Megszakítás folyamatban…"),
                );
            } else if matches!(
                event,
                Event::NewInput(..) | Event::Finder(..) | Event::Control(NEW | OPEN | SETTINGS)
            ) {
                panels::ask(
                    tr("Operation in Progress", "Művelet folyamatban"),
                    tr(
                        "Try again when the current operation finishes.",
                        "Próbáld újra a futó művelet befejezése után.",
                    ),
                    &[tr("OK", "Rendben")],
                );
            }
            return;
        }
        self.collect_fields();
        let tag = match event {
            Event::Control(tag) => tag,
            Event::Finder(paths, action) => {
                let extract = matches!(action.as_str(), "here" | "folder");
                if paths.is_empty() {
                    return;
                }
                if extract
                    && (paths.len() != 1
                        || paths[0].is_dir()
                        || engine::detect(&paths[0]).is_none())
                {
                    panels::ask(
                        tr("Unknown Archive", "Ismeretlen archívum"),
                        tr(
                            "Select one supported archive.",
                            "Jelölj ki egy támogatott archívumot.",
                        ),
                        &[tr("OK", "Rendben")],
                    );
                    return;
                }
                self.load(paths, !extract);
                match action.as_str() {
                    "zip" | "seven" => {
                        self.format_idx = usize::from(action == "seven");
                        self.name = self.source_name();
                        self.render();
                        self.launch(Operation::Pack);
                    }
                    "password" => {
                        if !self.format().protected() {
                            self.format_idx = 0;
                            self.name = self.source_name();
                        }
                        self.lock = true;
                        self.render();
                        let _: bool =
                            msg_send![self.window,makeFirstResponder:self.fields.password];
                    }
                    "here" => self.launch(Operation::Here),
                    "folder" => {
                        if let Some(dir) = panels::choose(true, false, Some(&self.dest)).pop() {
                            self.dest = dir;
                            self.render();
                            self.launch(Operation::Unpack);
                        }
                    }
                    _ => {}
                }
                return;
            }
            Event::NewInput(paths, force) => {
                self.load(paths, force);
                return;
            }
            _ => return,
        };
        match tag {
            NEW | OPEN => {
                let paths = panels::choose(false, tag == NEW, None);
                if tag == OPEN && paths.first().is_some_and(|p| engine::detect(p).is_none()) {
                    panels::ask(
                        tr("Unknown Archive", "Ismeretlen archívum"),
                        tr(
                            "Choose a supported archive or the appropriate file from a volume set.",
                            "Válassz támogatott archívumot vagy egy kötetsorozat első részét.",
                        ),
                        &[tr("OK", "Rendben")],
                    );
                } else {
                    self.load(paths, tag == NEW)
                }
                return;
            }
            SETTINGS => {
                if !settings::show() {
                    return;
                }
                panels::menu(self.delegate);
            }
            HOME => self.reset(),
            REVEAL if self.page == Page::Done => {
                panels::reveal(&self.result);
                return;
            }
            FILES if self.page == Page::Pack => {
                let s = self
                    .inputs
                    .iter()
                    .take(12)
                    .map(|p| p.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("\n");
                let extra = if self.inputs.len() > 12 {
                    localized!(
                        "\n… and {} more",
                        "\n… és még {} elem",
                        self.inputs.len() - 12
                    )
                } else {
                    String::new()
                };
                if panels::ask(
                    tr("Selected Items", "Kijelölt elemek"),
                    &format!("{s}{extra}"),
                    &[tr("Add…", "Hozzáadás…"), tr("Close", "Bezárás")],
                ) == 0
                {
                    for path in panels::choose(false, true, None) {
                        if !self.inputs.contains(&path) {
                            self.inputs.push(path);
                        }
                    }
                    if self.inputs.len() > 1 && self.format().single() {
                        self.format_idx = 0
                    }
                }
            }
            DIR if matches!(self.page, Page::Pack | Page::Unpack) => {
                if let Some(dest) = panels::choose(true, false, Some(&self.dest)).pop() {
                    self.dest = dest;
                }
            }
            TYPE if self.page == Page::Pack => {
                let idx = index(self.fields.format);
                let next = Format::WRITABLE[idx];
                if (self.lock || self.split) && !next.protected() {
                    panels::ask(
                        tr("Format Unavailable", "Ez a formátum itt nem választható"),
                        tr(
                            "Turn off password protection and splitting before changing formats.",
                            "A váltáshoz előbb kapcsold ki a jelszóvédelmet és a darabolást.",
                        ),
                        &[tr("OK", "Rendben")],
                    );
                } else {
                    let default_name = self.name == self.source_name();
                    self.format_idx = idx;
                    if default_name {
                        self.name = self.source_name();
                    }
                }
            }
            LOCK if self.page == Page::Pack => {
                self.lock = !self.lock;
                if !self.lock {
                    self.password = Zeroizing::default();
                    self.confirm = Zeroizing::default();
                }
            }
            SPLIT if self.page == Page::Pack => self.split = !self.split,
            PRESET if self.page == Page::Pack && self.split => {
                if let Some((n, u)) = index(self.fields.preset)
                    .checked_sub(1)
                    .and_then(|i| PRESET_VALUES.get(i))
                {
                    self.size = (*n).into();
                    self.unit = *u;
                }
            }
            ADVANCED if self.page == Page::Pack => self.advanced = !self.advanced,
            DISCLOSE if self.page == Page::Unpack => {
                if self.entries.is_none() {
                    self.launch(Operation::List);
                    return;
                }
                self.expanded = !self.expanded;
            }
            RUN if self.page == Page::Pack => {
                self.launch(Operation::Pack);
                return;
            }
            RUN if self.page == Page::Unpack => {
                self.launch(Operation::Unpack);
                return;
            }
            _ => return,
        }
        self.render();
        if tag == LOCK && self.lock {
            let _: bool = msg_send![self.window,makeFirstResponder:self.fields.password];
        }
    }
    fn pack_request(&self) -> Result<(PathBuf, Options, Split)> {
        let name = self.name.trim();
        ensure!(
            simple_name(name),
            tr(
                "Enter a valid archive name.",
                "Adj meg érvényes archívumnevet."
            )
        );
        let format = self.format();
        ensure!(
            !(self.lock || self.split) || format.protected(),
            tr(
                "This format does not support passwords or splitting.",
                "Ehhez a formátumhoz nem választható jelszó vagy darabolás."
            )
        );
        let mut opts = Options::new(format);
        opts.level = [Level::Fast, Level::Balanced, Level::Strong][self.level_idx];
        if self.lock {
            ensure!(
                !self.password.is_empty(),
                tr("Enter a password.", "Adj meg jelszót.")
            );
            ensure!(
                self.password == self.confirm,
                tr("The passwords do not match.", "A két jelszó nem egyezik.")
            );
            opts.password = Some(self.password.to_string());
        }
        let split = if self.split {
            let n = size_bytes(&self.size, self.unit)?;
            if self.mode == 0 {
                ensure!(
                    format != Format::Zip || n <= u32::MAX as u64,
                    tr(
                        "ZIP volumes cannot exceed 4,294,967,295 bytes.",
                        "A ZIP-kötet legfeljebb 4 294 967 295 bájt lehet."
                    )
                );
                Split::Volumes(n)
            } else {
                Split::Independent(n)
            }
        } else {
            Split::None
        };
        let output = self.dest.join(format!("{name}.{}", format.extension()));
        Ok((output, opts, split))
    }
    unsafe fn launch(&mut self, op: Operation) {
        let inputs = self.inputs.clone();
        let (output, settings) = if op == Operation::Pack {
            match self.pack_request() {
                Ok((mut path, opts, split)) => {
                    if path.symlink_metadata().is_ok() {
                        let ext = opts.format.extension();
                        let Some(next) = suggest_name(&self.dest, self.name.trim(), ext) else {
                            panels::ask(
                                tr("Name Unavailable", "Foglalt fájlnév"),
                                tr(
                                    "Enter a different name or choose another destination.",
                                    "Adj meg egy másik nevet vagy válassz másik célmappát.",
                                ),
                                &[tr("OK", "Rendben")],
                            );
                            return;
                        };
                        if panels::ask(
                            tr(
                                "A file with this name already exists",
                                "Már létezik ilyen nevű fájl",
                            ),
                            &localized!(
                                "Keep the original file and save the new archive as\n\n{next}.{ext}?",
                                "Az eredeti fájl megmarad. Mentés a következő néven?\n\n{next}.{ext}"
                            ),
                            &[tr("Save As", "Mentés új néven"), tr("Cancel", "Mégse")],
                        ) != 0
                        {
                            return;
                        }
                        self.name = next;
                        path = self.dest.join(format!("{}.{ext}", self.name));
                    }
                    (path, Some((opts, split)))
                }
                Err(e) => {
                    panels::ask(
                        tr("Check Your Settings", "Ellenőrizd a beállításokat"),
                        &e.to_string(),
                        &[tr("OK", "Rendben")],
                    );
                    return;
                }
            }
        } else if op == Operation::Here {
            (self.dest.clone(), None)
        } else {
            (unique_folder(&self.dest, &self.name), None)
        };
        let selected = if op == Operation::Unpack {
            let s = table::selected();
            (!s.is_empty()).then_some(s)
        } else {
            None
        };
        let pwd = if op != Operation::Pack && !self.password.is_empty() {
            Some(self.password.clone())
        } else {
            None
        };
        let (tx, rx) = mpsc::channel();
        let context = Context::default();
        let ctx = context.clone();
        let job = std::thread::Builder::new()
            .name("RZip".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Result<Product> {
                        let pass = pwd.as_ref().map(|p| p.as_str());
                        if let Some((opts, split)) = settings {
                            let files = engine::create(&inputs, &output, &opts, split, &ctx)?;
                            let first = files.first().context(tr(
                                "No output file was created.",
                                "Nincs kimeneti fájl.",
                            ))?;
                            let bytes = files
                                .iter()
                                .filter_map(|p| p.metadata().ok())
                                .map(|m| m.len())
                                .sum::<u64>();
                            Ok(Product::Wrote(first.clone(), Some((files.len(), bytes))))
                        } else if op == Operation::List {
                            Ok(Product::Listing(engine::list(&inputs[0], pass, &ctx)?))
                        } else {
                            if op == Operation::Here {
                                engine::extract_here(&inputs[0], &output, pass, &ctx)?;
                            } else {
                                engine::extract(
                                    &inputs[0],
                                    &output,
                                    pass,
                                    selected.as_ref(),
                                    &ctx,
                                )?;
                            }
                            Ok(Product::Wrote(output, None))
                        }
                    },
                ))
                .unwrap_or_else(|_| {
                    Err(anyhow::anyhow!(tr(
                        "Processing stopped unexpectedly. Check the files.",
                        "A feldolgozás váratlanul leállt. Ellenőrizd a fájlokat."
                    )))
                });
                let _ = tx.send(result);
            });
        if let Err(e) = job {
            panels::ask(
                tr("Could Not Start Operation", "A művelet nem indítható"),
                &e.to_string(),
                &[tr("OK", "Rendben")],
            );
            return;
        }
        self.job = Some(Job {
            context,
            op,
            rx,
            started: std::time::Instant::now(),
        });
        ACTIVE.set(true);
        updates::working(true);
        self.render();
    }
    unsafe fn tick(&mut self) {
        let Some(job) = self.job.as_ref() else { return };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!(tr(
                "The operation stopped unexpectedly.",
                "A művelet váratlanul leállt."
            ))),
            Err(mpsc::TryRecvError::Empty) => {
                if !job.context.cancelled() {
                    self.update_progress(job)
                }
                return;
            }
        };
        ACTIVE.set(false);
        updates::working(false);
        let job = self.job.take().unwrap();
        match result {
            Ok(Product::Listing(entries)) => {
                self.entries = Some(Arc::new(entries));
                self.expanded = true;
            }
            Ok(Product::Wrote(path, summary)) => {
                self.reset();
                self.page = Page::Done;
                self.result = path;
                self.summary = summary;
            }
            Err(_) if job.context.cancelled() => {}
            Err(e) => {
                if let Some(too_large) = e.downcast_ref::<TooLarge>() {
                    let answer = panels::ask(
                        tr(
                            "File Too Large for an Independent Archive",
                            "Egy fájl nem fér el önálló csomagként",
                        ),
                        &if settings::hungarian() {
                            too_large.to_string()
                        } else {
                            format!(
                                "{} needs {} bytes as a separate archive. The limit is {} bytes.",
                                too_large.name, too_large.size, too_large.limit
                            )
                        },
                        &[
                            tr("Increase Size", "Méret növelése"),
                            tr("Use Volumes", "Többkötetes mód"),
                            tr("Cancel", "Mégse"),
                        ],
                    );
                    if answer == 0 {
                        self.unit = 2;
                        self.size = too_large.size.div_ceil(1_000_000).to_string();
                    } else if answer == 1 {
                        self.mode = 0;
                        self.render();
                        self.launch(Operation::Pack);
                        return;
                    }
                } else {
                    let detail = errors::describe(&e);
                    if job.op != Operation::Pack && password_error(&detail) {
                        self.password = Zeroizing::default();
                        if let Some(pass) = panels::password(&detail) {
                            self.password = Zeroizing::new(pass);
                            self.render();
                            self.launch(job.op);
                            return;
                        }
                    } else {
                        panels::ask(
                            tr("Operation Failed", "A művelet nem sikerült"),
                            &detail,
                            &[tr("OK", "Rendben")],
                        );
                    }
                }
            }
        }
        self.render();
    }
}
fn main() {
    autoreleasepool(|_| unsafe {
        settings::initialize();
        let application: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: bool = msg_send![application,setActivationPolicy:0isize];
        let delegate = delegate();
        let _: () = msg_send![application,setDelegate:delegate];
        updates::initialize();
        panels::menu(delegate);
        incoming::setup(delegate);
        let w: Id = msg_send![class!(NSWindow), alloc];
        let w: Id = msg_send![w,initWithContentRect:rect(0.,0.,WIDTH,278.),styleMask:7usize,backing:2usize,defer:false];
        let _: () = msg_send![w,setDelegate:delegate];
        let _: () = msg_send![w,setReleasedWhenClosed:false];
        let _: () = msg_send![w,setTitle:ns("RZip")];
        let _: () = msg_send![w,setTitlebarAppearsTransparent:true];
        let mut app = App {
            delegate,
            window: w,
            ..Default::default()
        };
        app.render();
        CURRENT.set(Some(app));
        let _: () = msg_send![w, center];
        let _: () = msg_send![w,makeKeyAndOrderFront:NIL];
        let _: () = msg_send![application,activateIgnoringOtherApps:true];
        let timer: Id = msg_send![class!(NSTimer),scheduledTimerWithTimeInterval:0.065f64,target:delegate,selector:sel!(tick:),userInfo:NIL,repeats:true];
        let _: () = msg_send![timer,setTolerance:0.012f64];
        let args = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .collect::<Vec<_>>();
        if !args.is_empty() {
            incoming_paths(args, false)
        }
        let _: () = msg_send![application, run];
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_files_keep_their_names() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        for n in ["Átadás.tar.gz", "Átadás 2.tar.gz"] {
            std::fs::write(dir.join(n), b"test").unwrap();
        }
        assert_eq!(suggest_name(dir, "Átadás", "tar.gz").unwrap(), "Átadás 3");
        assert_eq!(std::fs::read(dir.join("Átadás.tar.gz")).unwrap(), b"test");
    }

    #[test]
    fn custom_size_and_validation() {
        assert_eq!(size_bytes("1,5", 3).unwrap(), 1_500_000_000);
        assert!(size_bytes("0", 2).is_err());
        assert!(size_bytes("NaN", 2).is_err());
        for s in ["..", "../x", "a/b", "a:b", ""] {
            assert!(!simple_name(s));
        }
    }
    #[test]
    fn secure_form() {
        let mut form = App {
            name: "Teszt".into(),
            lock: true,
            ..Default::default()
        };
        assert!(form.pack_request().is_err());
        form.password = Zeroizing::new("x".into());
        assert!(form.pack_request().is_err());
        form.confirm = Zeroizing::new("x".into());
        assert!(form.pack_request().unwrap().1.password.is_some());
    }
}
