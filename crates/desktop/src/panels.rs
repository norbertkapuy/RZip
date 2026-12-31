//! AppKit menus and modal panels. All functions run on the main thread.
use crate::settings::tr;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};
use std::path::{Path, PathBuf};

type Obj = Retained<AnyObject>;

unsafe fn submenu(parent: &Obj, title: &str) -> Obj {
    let title = NSString::from_str(title);
    let item: Obj = msg_send![parent, addItemWithTitle: &*title,
                                      action: None::<Sel>,
                                      keyEquivalent: &*NSString::from_str("")];
    let raw: Allocated<AnyObject> = msg_send![class!(NSMenu), alloc];
    let menu: Obj = msg_send![raw, initWithTitle: &*title];
    let _: () = msg_send![&item, setSubmenu: &*menu];
    menu
}

unsafe fn item(menu: &Obj, title: &str, action: Sel, key: &str) -> Obj {
    msg_send![menu, addItemWithTitle: &*NSString::from_str(title),
                        action: action,
                        keyEquivalent: &*NSString::from_str(key)]
}

unsafe fn separator(menu: &Obj) {
    let line: Obj = msg_send![class!(NSMenuItem), separatorItem];
    let _: () = msg_send![menu, addItem: &*line];
}

/// # Safety
/// Run on the AppKit main thread.
pub unsafe fn licences() {
    let choice = ask(
        tr(
            "RZip – Licenses and Source Code",
            "RZip – Licencek és forráskód",
        ),
        tr(
            "© 2026 Norbert Kapuy · Apache 2.0\n\nRZip uses ms-compress under GNU LGPL 2.1 to extract CAB files. LZX © 2012–2016 Eric Biggers. Quantum © 2003–2023 Stuart Caie, Matthew Russotto and © 1999–2026 Igor Pavlov.\n\nRZip uses bzip2-turbo for Bzip2 compression and extraction (LGPL 2.1 or later, MIT adapters).\n\nTo modify either library, download the matching relink archive from RZip Releases.",
            "© 2026 Norbert Kapuy · Apache 2.0\n\nA CAB-fájlok kibontásához az RZip az ms-compress könyvtárat használja a GNU LGPL 2.1 feltételei szerint. LZX © 2012–2016 Eric Biggers. Quantum © 2003–2023 Stuart Caie, Matthew Russotto és © 1999–2026 Igor Pavlov.\n\nA Bzip2-tömörítést és -kibontást a bzip2-turbo végzi (LGPL 2.1 vagy újabb, MIT-licencű adapterek).\n\nA könyvtárak módosításához töltsd le a kiadáshoz tartozó újralinkelési csomagot.",
        ),
        &[
            tr("Show Licenses", "Licencek a Finderben"),
            tr("Rebuild Guide", "Újrafordítási útmutató"),
            tr("Close", "Bezárás"),
        ],
    );
    if choice < 2
        && let Ok(exe) = std::env::current_exe()
        && let Some(contents) = exe.parent().and_then(Path::parent)
    {
        let resources = contents.join("Resources");
        reveal(&resources.join(if choice == 0 {
            "licences/THIRD_PARTY.txt"
        } else {
            "CAB.md"
        }));
    }
}

/// # Safety
/// The application delegate must implement the licensing and file menu selectors
/// below and remain alive for the lifetime of the app.
pub unsafe fn menu(delegate: *mut AnyObject) {
    let app: Obj = msg_send![class!(NSApplication), sharedApplication];
    let bar: Obj = msg_send![class!(NSMenu), new];
    let main = submenu(&bar, "RZip");
    item(
        &main,
        tr("About RZip", "Az RZip névjegye"),
        sel!(orderFrontStandardAboutPanel:),
        "",
    );
    let updater = crate::updates::controller();
    if !updater.is_null() {
        let check = item(
            &main,
            tr("Check for Updates…", "Frissítések keresése…"),
            sel!(checkForUpdates:),
            "",
        );
        let _: () = msg_send![&check,setTarget:updater];
    }
    let settings = item(&main, tr("Settings…", "Beállítások…"), sel!(settings:), ",");
    let _: () = msg_send![&settings,setTarget:delegate];
    let licenses = item(
        &main,
        tr("Licenses and Source Code…", "Licencek és forráskód…"),
        sel!(showLicences:),
        "",
    );
    let _: () = msg_send![&licenses, setTarget: delegate];
    separator(&main);
    let services = submenu(&main, tr("Services", "Szolgáltatások"));
    let _: () = msg_send![&app, setServicesMenu: &*services];
    separator(&main);
    item(&main, tr("Hide RZip", "RZip elrejtése"), sel!(hide:), "h");
    let others = item(
        &main,
        tr("Hide Others", "Többi elrejtése"),
        sel!(hideOtherApplications:),
        "h",
    );
    let command_option: usize = (1 << 20) | (1 << 19);
    let _: () = msg_send![&others, setKeyEquivalentModifierMask: command_option];
    item(
        &main,
        tr("Show All", "Összes megjelenítése"),
        sel!(unhideAllApplications:),
        "",
    );
    separator(&main);
    item(
        &main,
        tr("Quit RZip", "Kilépés az RZipből"),
        sel!(terminate:),
        "q",
    );

    let file = submenu(&bar, tr("File", "Fájl"));
    for (title, action, key) in [
        (tr("New Archive…", "Új archívum…"), sel!(pickCreate:), "n"),
        (
            tr("Open Archive…", "Archívum megnyitása…"),
            sel!(pickExtract:),
            "o",
        ),
        (tr("Home", "Kezdőablak"), sel!(home:), "1"),
    ] {
        let entry = item(&file, title, action, key);
        let _: () = msg_send![&entry, setTarget: delegate];
    }
    separator(&file);
    item(
        &file,
        tr("Close Window", "Ablak bezárása"),
        sel!(performClose:),
        "w",
    );

    // Let the active text editor decide which commands are available.
    let edit = submenu(&bar, tr("Edit", "Szerkesztés"));
    item(&edit, tr("Undo", "Visszavonás"), sel!(undo:), "z");
    let redo = item(&edit, tr("Redo", "Újra"), sel!(redo:), "z");
    let command_shift: usize = (1 << 20) | (1 << 17);
    let _: () = msg_send![&redo, setKeyEquivalentModifierMask: command_shift];
    separator(&edit);
    item(&edit, tr("Cut", "Kivágás"), sel!(cut:), "x");
    item(&edit, tr("Copy", "Másolás"), sel!(copy:), "c");
    item(&edit, tr("Paste", "Beillesztés"), sel!(paste:), "v");
    item(
        &edit,
        tr("Select All", "Összes kijelölése"),
        sel!(selectAll:),
        "a",
    );

    let windows = submenu(&bar, tr("Window", "Ablak"));
    item(
        &windows,
        tr("Minimize", "Kis méret"),
        sel!(performMiniaturize:),
        "m",
    );
    item(
        &windows,
        tr("Bring All to Front", "Összes előrehozása"),
        sel!(arrangeInFront:),
        "",
    );
    let _: () = msg_send![&app, setWindowsMenu: &*windows];
    let _: () = msg_send![&app, setMainMenu: &*bar];
}

/// # Safety
/// Call from AppKit's main thread with no UI state borrowed across runModal.
pub unsafe fn choose(folder: bool, create: bool, start: Option<&Path>) -> Vec<PathBuf> {
    let panel: Obj = msg_send![class!(NSOpenPanel), openPanel];
    let (message, prompt) = if folder {
        (
            tr("Choose a destination folder", "Válassz célmappát"),
            tr("Choose", "Kiválasztás"),
        )
    } else if create {
        (
            tr(
                "Choose files and folders to compress",
                "Válassz fájlokat és mappákat a tömörítéshez",
            ),
            tr("Add", "Hozzáadás"),
        )
    } else {
        (
            tr(
                "Choose an archive to extract",
                "Válassz egy kibontandó archívumot",
            ),
            tr("Open", "Megnyitás"),
        )
    };
    let _: () = msg_send![&panel, setMessage: &*NSString::from_str(message)];
    let _: () = msg_send![&panel, setPrompt: &*NSString::from_str(prompt)];
    let _: () = msg_send![&panel, setCanChooseFiles: !folder];
    let _: () = msg_send![&panel, setCanChooseDirectories: folder || create];
    let _: () = msg_send![&panel, setAllowsMultipleSelection: create && !folder];
    let _: () = msg_send![&panel, setCanCreateDirectories: folder];
    if let Some(url) = start.and_then(NSURL::from_directory_path) {
        let _: () = msg_send![&panel, setDirectoryURL: &*url];
    }
    let response: isize = msg_send![&panel, runModal];
    if response != 1 {
        return Vec::new();
    }
    let urls: Retained<NSArray<NSURL>> = msg_send![&panel, URLs];
    // Fail an incomplete selection instead of silently archiving fewer files.
    let mut paths = Vec::with_capacity(urls.count());
    for index in 0..urls.count() {
        let url = urls.objectAtIndex(index);
        if url.isFileURL()
            && let Some(path) = url.to_file_path()
        {
            paths.push(path);
        } else {
            ask(
                tr("Cannot Open Selection", "A kijelölés nem nyitható meg"),
                tr(
                    "Choose files available on this Mac.",
                    "Válassz helyben elérhető fájlokat.",
                ),
                &[tr("OK", "Rendben")],
            );
            return Vec::new();
        }
    }
    paths
}

pub(super) unsafe fn alert(title: &str, detail: &str, choices: &[&str]) -> Obj {
    let dialog: Obj = msg_send![class!(NSAlert), new];
    let _: () = msg_send![&dialog, setMessageText: &*NSString::from_str(title)];
    let _: () = msg_send![&dialog, setInformativeText: &*NSString::from_str(detail)];
    for &choice in choices {
        let button: Obj = msg_send![&dialog, addButtonWithTitle: &*NSString::from_str(choice)];
        if [
            tr("Cancel", "Mégse"),
            tr("Cancel", "Megszakítás"),
            tr("Close", "Bezárás"),
        ]
        .contains(&choice)
        {
            let _: () = msg_send![&button, setKeyEquivalent: &*NSString::from_str("\u{1b}")];
        }
    }
    dialog
}

/// # Safety
/// Call from the main thread. The last choice should be cancellation.
pub unsafe fn ask(title: &str, detail: &str, options: &[&str]) -> usize {
    let dialog = alert(title, detail, options);
    let response: isize = msg_send![&dialog, runModal];
    // NSAlert numbers explicit buttons from 1000 in the order added.
    usize::try_from(response.saturating_sub(1000))
        .ok()
        .filter(|&i| i < options.len())
        .unwrap_or_else(|| options.len().saturating_sub(1))
}

/// # Safety
/// Call from the main thread. The caller owns the returned secret.
pub unsafe fn password(detail: &str) -> Option<String> {
    let dialog = alert(
        tr("Archive Password", "Az archívum jelszava"),
        detail,
        &[tr("Continue", "Folytatás"), tr("Cancel", "Mégse")],
    );
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(296.0, 26.0));
    let raw: Allocated<AnyObject> = msg_send![class!(NSSecureTextField), alloc];
    let field: Obj = msg_send![raw, initWithFrame: frame];
    let label = NSString::from_str(tr("Password", "Jelszó"));
    let _: () = msg_send![&field, setPlaceholderString: &*label];
    let _: () = msg_send![&field, setAccessibilityLabel: &*label];
    let _: () = msg_send![&dialog, setAccessoryView: &*field];
    let window: Obj = msg_send![&dialog, window];
    let _: () = msg_send![&window, setInitialFirstResponder: &*field];
    loop {
        let _: bool = msg_send![&window, makeFirstResponder: &*field];
        let response: isize = msg_send![&dialog, runModal];
        let password = if response == 1000 {
            let value: Retained<NSString> = msg_send![&field, stringValue];
            Some(value.to_string())
        } else {
            None
        };
        let _: () = msg_send![&field, setStringValue: &*NSString::from_str("")];
        if !matches!(&password, Some(s) if s.is_empty()) {
            return password;
        }
        let _: () = msg_send![&dialog, setInformativeText: &*NSString::from_str(tr("Enter the password to continue.","Add meg a jelszót a folytatáshoz."))];
    }
}

/// # Safety
/// Call from the main thread. Reveal the item instead of opening the contents.
pub unsafe fn reveal(path: &Path) {
    if let Some(url) = NSURL::from_path(path, path.is_dir(), None) {
        let urls = NSArray::from_retained_slice(&[url]);
        let workspace: Obj = msg_send![class!(NSWorkspace), sharedWorkspace];
        let _: () = msg_send![&workspace, activateFileViewerSelectingURLs: &*urls];
    }
}
