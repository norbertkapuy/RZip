//! Preferences are loaded on the AppKit thread. Workers only read the language.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
static HUNGARIAN: AtomicBool = AtomicBool::new(false);
pub fn hungarian() -> bool {
    HUNGARIAN.load(Ordering::Relaxed)
}
pub fn tr(en: &'static str, hu: &'static str) -> &'static str {
    if hungarian() { hu } else { en }
}

const KEYS: [&str; 5] = [
    "InterfaceLanguage",
    "ArchiveFormat",
    "CompressionLevel",
    "SplitMode",
    "PartSize",
];
const DEFAULTS: [usize; 5] = [0, 0, 1, 0, 3];
const COUNTS: [usize; 5] = [2, 8, 3, 2, PRESET_VALUES.len()];
pub struct Preferences {
    language: usize,
    pub format: usize,
    pub level: usize,
    pub mode: usize,
    pub part: usize,
}
impl Preferences {
    fn validated(mut values: [usize; 5]) -> Self {
        for i in 0..values.len() {
            if values[i] >= COUNTS[i] {
                values[i] = DEFAULTS[i];
            }
        }
        let [language, format, level, mode, part] = values;
        Self {
            language,
            format,
            level,
            mode,
            part,
        }
    }
    pub unsafe fn read() -> Self {
        let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
        Self::from_store(defaults)
    }
    unsafe fn from_store(defaults: Id) -> Self {
        let mut values = DEFAULTS;
        for (i, key) in KEYS.iter().enumerate() {
            let obj: Id = msg_send![defaults,objectForKey:ns(key)];
            if !obj.is_null() {
                let n: isize = msg_send![defaults,integerForKey:ns(key)];
                values[i] = n as usize;
            }
        }
        Self::validated(values)
    }
}
pub unsafe fn initialize() {
    HUNGARIAN.store(Preferences::read().language == 1, Ordering::Relaxed);
}

pub unsafe fn show() -> bool {
    let prefs = Preferences::read();
    let dialog = panels::alert(
        tr("Settings", "Beállítások"),
        tr(
            "Language changes immediately. Other defaults apply to new archives.",
            "A nyelv azonnal változik. A többi beállítás az új archívumokra érvényes.",
        ),
        &[tr("Save", "Mentés"), tr("Cancel", "Mégse")],
    );
    let view: Id = msg_send![class!(NSView), alloc];
    let view: Id = msg_send![view,initWithFrame:rect(0.,0.,WIDTH,280.)];
    let canvas = Canvas {
        view,
        delegate: NIL,
        height: 280.,
    };
    canvas.panel(0., 40.);
    canvas.panel(52., 80.);
    canvas.divider(92.);
    canvas.panel(144., 80.);
    canvas.divider(184.);
    let mut controls = [NIL; 5];
    for (i, (label, titles, selected, top)) in [
        (
            tr("Language", "Nyelv"),
            &["English", "Magyar"][..],
            prefs.language,
            0.,
        ),
        (
            tr("Archive format", "Archívumformátum"),
            &EXTENSIONS[..8],
            prefs.format,
            52.,
        ),
        (
            tr("Compression level", "Tömörítési szint"),
            &[
                tr("Fast", "Gyors"),
                tr("Balanced", "Kiegyensúlyozott"),
                tr("Strong", "Erős"),
            ][..],
            prefs.level,
            92.,
        ),
        (
            tr("Split mode", "Darabolás módja"),
            &[
                tr("Multiple volumes", "Többkötetes archívum"),
                tr("Independent archives", "Önálló archívumok"),
            ][..],
            prefs.mode,
            144.,
        ),
        (
            tr("Part size", "Részméret"),
            &["100 MB", "500 MB", "1 GB", "2 GB", "4 GB"][..],
            prefs.part,
            184.,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        canvas.row(label, top);
        controls[i] = canvas.popup(titles, selected, 0, label, top, 244.);
    }
    let update = updates::mode().map(|mode| {
        let label = tr("Updates", "Frissítések");
        canvas.panel(236., 40.);
        canvas.row(label, 236.);
        canvas.popup(
            &[
                tr("Manual", "Kézi"),
                tr("Check daily", "Napi ellenőrzés"),
                tr("Install on quit", "Telepítés kilépéskor"),
            ],
            mode,
            0,
            label,
            236.,
            244.,
        )
    });
    let _: () = msg_send![&dialog,setAccessoryView:view];
    release(view);
    let window: Id = msg_send![&dialog, window];
    let _: () = msg_send![window,setInitialFirstResponder:controls[0]];
    let response: isize = msg_send![&dialog, runModal];
    if response != 1000 {
        return false;
    }
    let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
    if let Some(control) = update {
        updates::set_mode(index(control));
    }
    save(defaults, controls.map(|control| index(control)));
    initialize();
    true
}
unsafe fn save(defaults: Id, values: [usize; 5]) {
    for (value, key) in values.into_iter().zip(KEYS) {
        let _: () = msg_send![defaults,setInteger:value as isize,forKey:ns(key)];
    }
}

#[test]
fn invalid_preferences_restore_defaults() {
    let prefs = Preferences::validated([usize::MAX, 8, 3, 2, 5]);
    assert_eq!(
        [
            prefs.language,
            prefs.format,
            prefs.level,
            prefs.mode,
            prefs.part
        ],
        DEFAULTS
    );
    assert_eq!(PRESET_VALUES[prefs.part], ("2", 3));
    assert_eq!(tr("English", "Magyar"), "English");
}

#[test]
fn saved_settings_survive_reopening_the_store() {
    autoreleasepool(|_| unsafe {
        let suite = ns(&format!(
            "local.3zip.preferences-test-{}",
            std::process::id()
        ));
        let open = || -> Id {
            let alloc: Id = msg_send![class!(NSUserDefaults), alloc];
            msg_send![alloc,initWithSuiteName:suite]
        };
        let first = open();
        save(first, [1, 2, 0, 1, 4]);
        release(first);
        let second = open();
        let prefs = Preferences::from_store(second);
        let _: () = msg_send![second,removePersistentDomainForName:suite];
        release(second);
        assert_eq!(
            [
                prefs.language,
                prefs.format,
                prefs.level,
                prefs.mode,
                prefs.part
            ],
            [1, 2, 0, 1, 4]
        );
    });
}
