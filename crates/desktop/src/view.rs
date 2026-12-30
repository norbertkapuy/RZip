//! Compact, top-aligned layouts for both document states. The AppKit view
//! hierarchy owns every handle in Fields until render() replaces the hierarchy.
use super::*;
use objc2_foundation::{NSPoint, NSRect};

const ROW: f64 = 40.;
const PAD: f64 = 21.;
const RIGHT: f64 = WIDTH - PAD;

unsafe fn centered(v: Id) {
    let _: () = msg_send![v,setAlignment:1isize];
}
impl App {
    fn height(&self) -> f64 {
        if self.job.is_some() {
            return 164.;
        }
        match self.page {
            Page::Welcome => 276.,
            Page::Pack => {
                367. + ROW
                    * (2 * usize::from(self.lock)
                        + 2 * usize::from(self.split)
                        + usize::from(self.advanced && self.format() != Format::Tar))
                        as f64
            }
            Page::Unpack => 237. + if self.expanded { 230. } else { 0. },
            Page::Done => 175.,
        }
    }
    pub(super) unsafe fn render(&mut self) {
        self.fields = Fields::default();
        let h = self.height();
        let _: bool = msg_send![self.window,makeFirstResponder:NIL];
        let old: NSRect = msg_send![self.window, frame];
        let content = rect(0., 0., WIDTH, h);
        let mut frame: NSRect = msg_send![self.window,frameRectForContentRect:content];
        frame.origin = NSPoint::new(
            old.origin.x,
            old.origin.y + old.size.height - frame.size.height,
        );
        let screen: Id = msg_send![self.window, screen];
        if !screen.is_null() {
            let bounds: NSRect = msg_send![screen, visibleFrame];
            frame.origin.y = frame
                .origin
                .y
                .min(bounds.origin.y + bounds.size.height - frame.size.height)
                .max(bounds.origin.y);
        }
        let _: () = msg_send![self.window,setFrame:frame,display:false];
        let view = incoming::backdrop(content);
        let c = Canvas {
            view,
            delegate: self.delegate,
            height: h,
        };
        let _: () = msg_send![self.window,setContentView:view];
        release(view);
        if self.job.is_some() {
            self.busy(&c);
        } else {
            match self.page {
                Page::Welcome => self.welcome(&c),
                Page::Pack => self.pack(&c),
                Page::Unpack => self.unpack(&c),
                Page::Done => self.done(&c),
            }
        }
        let _: () = msg_send![self.window, recalculateKeyViewLoop];
    }
    unsafe fn welcome(&self, c: &Canvas) {
        // The welcome image follows the window appearance independently of Dock settings.
        let img: Id = msg_send![class!(NSImage), imageNamed:ns("WelcomeIcon")];
        c.picture(img, (WIDTH - 88.) / 2., 6., 88.);
        centered(c.label(
            tr(
                "Drop files or folders here",
                "Húzd ide a fájlokat vagy mappákat",
            ),
            12.,
            105.,
            WIDTH - 24.,
            20.,
            0.3,
        ));
        centered(c.muted(
            tr(
                "Open an archive to browse its contents and choose what to extract.",
                "Egy archívum megnyitásával a tartalmát is kiválaszthatod.",
            ),
            12.,
            137.,
            WIDTH - 24.,
        ));
        c.primary(tr("New Archive…", "Új archívum…"), NEW, 57., 183., 188.);
        c.button(
            tr("Open Archive…", "Archívum megnyitása…"),
            OPEN,
            250.,
            183.,
            209.,
        );
        centered(c.muted("⌘N", 57., 221., 188.));
        centered(c.muted("⌘O", 250., 221., 209.));
    }
    unsafe fn destination(&self, c: &Canvas, top: f64) {
        c.row(tr("Destination", "Célmappa"), top);
        let title = self.dest.to_string_lossy();
        let v = c.muted(&title, 143., top + 12., 232.);
        let _: () = msg_send![v,setAlignment:2isize];
        let _: () = msg_send![v,setToolTip:ns(&title)];
        c.button(tr("Change…", "Módosítás…"), DIR, 377., top + 4., 108.);
    }
    unsafe fn pack(&mut self, c: &Canvas) {
        let label = if self.inputs.len() == 1 {
            file_name(&self.inputs[0])
        } else {
            localized!("{} items selected", "{} kijelölt elem", self.inputs.len())
        };
        c.header("folder.fill", tr("New Archive", "Új archívum"), &label);
        c.button(tr("Files…", "Kijelölés…"), FILES, RIGHT - 104., 16., 108.);
        let f = self.format();
        let single = self.inputs.len() == 1 && self.inputs[0].is_file();
        let names = if single {
            &EXTENSIONS[..]
        } else {
            &EXTENSIONS[..8]
        };
        let y = 70.;
        c.panel(y, 3. * ROW);
        c.divider(y + ROW);
        c.divider(y + 2. * ROW);
        c.row(tr("Name", "Név"), y);
        self.fields.name = c.field(
            &self.name,
            tr("Archive name", "Archívum neve"),
            false,
            147.,
            y,
            266.,
        );
        c.muted(&format!(".{}", f.extension()), 417., y + 12., 65.);
        self.destination(c, y + ROW);
        c.row(tr("Format", "Formátum"), y + 2. * ROW);
        self.fields.format = c.popup(
            names,
            self.format_idx,
            TYPE,
            tr("Format", "Formátum"),
            y + 2. * ROW,
            208.,
        );
        let mut y = y + 3. * ROW + 12.;
        let rows = 2 + 2 * usize::from(self.lock) + 2 * usize::from(self.split);
        c.panel(y, rows as f64 * ROW);
        c.toggle(
            tr("Password protection", "Jelszóvédelem"),
            self.lock,
            f.protected(),
            LOCK,
            y,
        );
        y += ROW;
        if self.lock {
            c.divider(y);
            c.row(tr("Password", "Jelszó"), y);
            self.fields.password = c.field(
                &self.password,
                tr("Password", "Jelszó"),
                true,
                201.,
                y,
                278.,
            );
            y += ROW;
            c.divider(y);
            c.row(tr("Repeat", "Jelszó újra"), y);
            self.fields.confirm = c.field(
                &self.confirm,
                tr("Confirm password", "Jelszó megerősítése"),
                true,
                201.,
                y,
                278.,
            );
            y += ROW;
        }
        c.divider(y);
        c.toggle(
            tr("Split archive", "Darabolás"),
            self.split,
            f.protected(),
            SPLIT,
            y,
        );
        y += ROW;
        if self.split {
            c.divider(y);
            c.row(tr("Mode", "Mód"), y);
            self.fields.mode = c.popup(
                &[
                    tr("Multiple volumes", "Többkötetes archívum"),
                    tr("Independent archives", "Önálló archívumok"),
                ],
                self.mode,
                0,
                tr("Split mode", "Darabolás módja"),
                y,
                234.,
            );
            y += ROW;
            c.divider(y);
            c.row(tr("Part size", "Részméret"), y);
            self.fields.preset = c.popup(
                &[
                    tr("Presets…", "Gyakori méret…"),
                    "100 MB",
                    "500 MB",
                    "1 GB",
                    "2 GB",
                    "4 GB",
                ],
                0,
                PRESET,
                tr("Size presets", "Gyakori méretek"),
                y,
                137.,
            );
            let _: () = msg_send![self.fields.preset,setFrame:c.frame(136.,y+5.,137.,30.)];
            self.fields.size = c.field(
                &self.size,
                tr("Part size", "Részméret"),
                false,
                277.,
                y,
                105.,
            );
            self.fields.unit = c.popup(
                &["B", "kB", "MB", "GB"],
                self.unit,
                0,
                tr("Unit", "Mértékegység"),
                y,
                95.,
            );
            y += ROW;
        }
        if f != Format::Tar {
            c.disclosure(
                tr("More Options", "További beállítások"),
                self.advanced,
                ADVANCED,
                y + 2.,
            );
            if self.advanced {
                y += ROW;
                c.row(tr("Compression level", "Tömörítési szint"), y);
                self.fields.level = c.popup(
                    &[
                        tr("Fast", "Gyors"),
                        tr("Balanced", "Kiegyensúlyozott"),
                        tr("Strong", "Erős"),
                    ],
                    self.level_idx,
                    0,
                    tr("Compression level", "Tömörítési szint"),
                    y,
                    209.,
                );
            }
        } else {
            c.muted(
                tr(
                    "TAR stores files without compression.",
                    "A TAR tömörítés nélkül csomagol.",
                ),
                27.,
                y + 11.,
                350.,
            );
        }
        let footer = c.height - 45.;
        c.button(tr("Cancel", "Mégse"), HOME, PAD - 5., footer, 99.);
        let profile = if f == Format::Tar {
            ""
        } else {
            [
                tr("Fast", "Gyors"),
                tr("Balanced", "Kiegyensúlyozott"),
                tr("Strong", "Erős"),
            ][self.level_idx]
        };
        if !self.advanced && f != Format::Tar {
            c.muted(profile, 123., footer + 7., 220.);
        }
        c.primary(tr("Compress", "Tömörítés"), RUN, RIGHT - 134., footer, 138.);
    }
    unsafe fn unpack(&mut self, c: &Canvas) {
        let path = &self.inputs[0];
        let archive = file_name(path);
        let mut sub = localized!(
            "{} archive",
            "{} archívum",
            engine::detect(path)
                .unwrap_or(Format::Zip)
                .extension()
                .to_uppercase()
        );
        if let Some(entries) = self.entries.as_ref() {
            let size = entries
                .iter()
                .filter(|e| !e.is_dir)
                .try_fold(0u64, |sum, e| sum.checked_add(e.size?));
            sub = localized!("Items: {}", "{} elem", entries.len());
            if let Some(bytes) = size {
                sub.push_str(&localized!(
                    " · {} extracted",
                    " · kibontva {}",
                    readable_size(bytes)
                ))
            }
        }
        c.header("doc.zipper", &archive, &sub);
        c.divider(69.);
        c.disclosure(tr("Contents", "Tartalom"), self.expanded, DISCLOSE, 73.);
        self.fields.detail = c.muted("", 250., 80., 241.);
        let _: () = msg_send![self.fields.detail,setAlignment:2isize];
        if self.expanded
            && let Some(entries) = self.entries.clone()
        {
            table::install(
                c.view,
                c.delegate,
                c.frame(22., 110., WIDTH - 44., 221.),
                entries,
            );
        }
        let y = c.height - 120.;
        c.panel(y, ROW);
        self.destination(c, y);
        let target = unique_folder(&self.dest, &self.name);
        let dest = localized!("New folder: {}", "Új mappa: {}", file_name(&target));
        let folder = c.muted(&dest, 28., y + 46., WIDTH - 56.);
        let _: () = msg_send![folder,setToolTip:ns(&target.to_string_lossy())];
        c.button(tr("Cancel", "Mégse"), HOME, PAD - 5., c.height - 45., 99.);
        self.fields.submit = c.primary(
            tr("Extract All", "Összes kibontása"),
            RUN,
            RIGHT - 185.,
            c.height - 45.,
            191.,
        );
        self.refresh_selection();
    }
    pub(super) unsafe fn refresh_selection(&self) {
        let selected = self.picked > 0;
        button_title(
            self.fields.submit,
            if selected {
                tr("Extract Selected", "Kijelöltek kibontása")
            } else {
                tr("Extract All", "Összes kibontása")
            },
        );
        let detail = if selected {
            localized!(
                "{} selected · {}",
                "{} kijelölve · {}",
                self.picked,
                readable_size(self.picked_bytes)
            )
        } else if self.expanded {
            tr("All items", "Minden elem").into()
        } else {
            tr("Select files", "Fájlok kijelölése").into()
        };
        set_text(self.fields.detail, &detail);
    }
    unsafe fn done(&self, c: &Canvas) {
        c.header(
            "checkmark.circle.fill",
            tr("Done", "Elkészült"),
            &match self.summary {
                Some((n, b)) => localized!(
                    "Files created: {} · {}",
                    "{} fájl · {}",
                    n,
                    readable_size(b)
                ),
                None => tr(
                    "The extracted items are in the destination folder.",
                    "A kijelölt tartalom elérhető a célmappában.",
                )
                .into(),
            },
        );
        let label = c.label(
            &self.result.to_string_lossy(),
            26.,
            75.,
            WIDTH - 52.,
            13.,
            0.,
        );
        let _: () = msg_send![label,setToolTip:ns(&self.result.to_string_lossy())];
        c.button(
            tr("New Task", "Új művelet"),
            HOME,
            PAD - 6.,
            c.height - 47.,
            124.,
        );
        c.primary(
            tr("Show in Finder", "Megjelenítés a Finderben"),
            REVEAL,
            RIGHT - 206.,
            c.height - 47.,
            211.,
        );
    }
    unsafe fn busy(&mut self, c: &Canvas) {
        let Some(job) = self.job.as_ref() else { return };
        let title = match job.op {
            Operation::List => tr("Reading contents…", "Tartalom beolvasása…"),
            Operation::Pack => tr("Compressing…", "Tömörítés…"),
            Operation::Unpack | Operation::Here => tr("Extracting…", "Kibontás…"),
        };
        c.header("archivebox.fill", title, &self.name);
        self.fields.progress = c.progress(72.);
        self.fields.detail = c.muted(tr("Preparing…", "Előkészítés…"), 26., c.height - 43., 315.);
        self.fields.submit = c.button(
            tr("Cancel", "Megszakítás"),
            STOP,
            RIGHT - 126.,
            c.height - 51.,
            130.,
        );
    }
    pub(super) unsafe fn update_progress(&self, job: &Job) {
        let bytes = job.context.bytes();
        let total = job.context.total();
        if total > 0 {
            let progress = self.fields.progress;
            let ratio = (bytes as f64 / total as f64).min(1.);
            let indeterminate: bool = msg_send![progress, isIndeterminate];
            if indeterminate {
                let _: () = msg_send![progress,stopAnimation:NIL];
                let _: () = msg_send![progress,setIndeterminate:false];
                let _: () = msg_send![progress,setMaxValue:1f64];
            }
            let _: () = msg_send![progress,setDoubleValue:ratio];
            let message = if ratio >= 1. {
                tr("Finishing…", "Véglegesítés…").into()
            } else {
                format!(
                    "{} / {} · {:.0}%",
                    readable_size(bytes),
                    readable_size(total),
                    ratio * 100.
                )
            };
            set_text(self.fields.detail, &message)
        } else if bytes > 0 {
            set_text(self.fields.detail, &readable_size(bytes));
        } else if job.started.elapsed().as_secs() >= 4 {
            set_text(
                self.fields.detail,
                tr(
                    "If macOS asks for access, respond to the prompt.",
                    "Ha a Mac engedélyt kér, válaszolj a kérésre.",
                ),
            );
        }
    }
}
