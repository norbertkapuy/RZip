//! Finder, Services and drop events. Only owned filesystem paths leave the
//! callback, so AppKit may drain the event's autorelease pool immediately.
use crate::settings::tr;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSArray, NSRect, NSString, NSURL};
use std::path::PathBuf;
use std::sync::OnceLock;

type Id = *mut AnyObject;

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSPasteboardTypeFileURL: *const NSString;
    static NSPasteboardURLReadingFileURLsOnlyKey: *const NSString;
    static NSFilenamesPboardType: *const NSString;
}

/// AppKit provides an NSArray of NSURLs for both the open event and the
/// NSURL-only pasteboard query. Never reinterpret an internet URL as a path.
fn file_urls(urls: &NSArray<NSURL>) -> Vec<PathBuf> {
    (0..urls.count())
        .filter_map(|i| {
            let url = urls.objectAtIndex(i);
            if url.isFileURL() {
                url.to_file_path()
            } else {
                None
            }
        })
        .filter(|p| p.is_absolute())
        .collect()
}

fn finder_request(path: &std::path::Path) -> anyhow::Result<crate::Event> {
    let metadata = path.symlink_metadata()?;
    anyhow::ensure!(metadata.is_file() && metadata.len() <= 16 * 1024 * 1024);
    let data = std::fs::read_to_string(path)?;
    std::fs::remove_file(path)?;
    let mut fields = data.split('\0');
    let action = fields.next().unwrap_or_default();
    anyhow::ensure!(matches!(
        action,
        "pack" | "zip" | "seven" | "password" | "here" | "folder"
    ));
    let paths: Vec<_> = fields.map(PathBuf::from).collect();
    anyhow::ensure!(!paths.is_empty() && paths.iter().all(|p| p.is_absolute()));
    Ok(crate::Event::Finder(paths, action.into()))
}

unsafe extern "C-unwind" fn open_urls(_: &AnyObject, _: Sel, _: Id, urls: &NSArray<NSURL>) {
    let paths = file_urls(urls);
    if let [path] = paths.as_slice()
        && path.extension().is_some_and(|v| v == "rziprequest")
        && let Ok(home) = std::env::var("HOME")
        && path.parent()
            == Some(
                PathBuf::from(home)
                    .join("Library/Containers/io.github.norbertkapuy.RZip.Finder/Data/tmp")
                    .as_path(),
            )
    {
        match finder_request(path) {
            Ok(event) => crate::enqueue(event),
            Err(_) => {
                crate::panels::ask(
                    tr("Finder request failed", "Finder-hiba"),
                    tr(
                        "Select the items again in Finder.",
                        "Jelöld ki újra az elemeket a Finderben.",
                    ),
                    &[tr("OK", "Rendben")],
                );
            }
        }
        return;
    }
    if !paths.is_empty() {
        crate::incoming_paths(paths, false);
    }
}

// Use the class-based API for multiple objects, not stringForType:, which
// can silently return just the first file of a multi-item Finder selection.
unsafe fn pasteboard_paths(board: Id) -> Vec<PathBuf> {
    if board.is_null() {
        return Vec::new();
    }
    unsafe {
        let classes: Retained<NSArray<AnyObject>> = NSArray::from_slice(&[class!(NSURL).as_ref()]);
        let yes: Id = msg_send![class!(NSNumber), numberWithBool: true];
        let options: Id = msg_send![class!(NSDictionary),
            dictionaryWithObject: yes, forKey: NSPasteboardURLReadingFileURLsOnlyKey];
        let urls: *const NSArray<NSURL> = msg_send![board, readObjectsForClasses: &*classes,
            options: options];
        if let Some(array) = urls.as_ref() {
            let files = file_urls(array);
            if !files.is_empty() {
                return files;
            }
        }

        // Some Services clients still supply a property list of filenames.
        // This data is untyped. Check the array and each member before use.
        let names: Id = msg_send![board, propertyListForType: NSFilenamesPboardType];
        if names.is_null() {
            return Vec::new();
        }
        let is_array: bool = msg_send![names, isKindOfClass: class!(NSArray)];
        if !is_array {
            return Vec::new();
        }
        let count: usize = msg_send![names, count];
        let mut files = Vec::new();
        for index in 0..count {
            let item: Id = msg_send![names, objectAtIndex: index];
            let string: bool = msg_send![item, isKindOfClass: class!(NSString)];
            if !string {
                continue;
            }
            let name = (&*item.cast::<NSString>()).to_string();
            if !name.contains('\0') && std::path::Path::new(&name).is_absolute() {
                files.push(PathBuf::from(name));
            }
        }
        files
    }
}

// NSServices expects the selector NSMessage:userData:error:. The error is
// an autoreleased NSString**, not NSError** as in many other Cocoa APIs.
unsafe extern "C-unwind" fn service(
    _: &AnyObject,
    _: Sel,
    board: Id,
    _: Id,
    error: *mut *mut NSString,
) {
    let paths = unsafe { pasteboard_paths(board) };
    if paths.is_empty() {
        if let Some(out) = unsafe { error.as_mut() } {
            *out = Retained::autorelease_ptr(NSString::from_str(tr(
                "RZip did not receive a local file or folder.",
                "Az RZip nem kapott helyi fájlt vagy mappát.",
            )));
        }
    } else {
        crate::incoming_paths(paths, true);
    }
}

/// Register these selectors before registering the application delegate class.
pub unsafe fn register(builder: &mut ClassBuilder) {
    unsafe {
        builder.add_method(
            sel!(application:openURLs:),
            open_urls as unsafe extern "C-unwind" fn(_, _, _, _),
        );
        builder.add_method(
            sel!(compressWithRZip:userData:error:),
            service as unsafe extern "C-unwind" fn(_, _, _, _, _),
        );
    }
}

/// Call during launch with the live app delegate.
pub unsafe fn setup(delegate: Id) {
    unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setServicesProvider: delegate];
    }
}

unsafe extern "C-unwind" fn entered(_: &AnyObject, _: Sel, sender: Id) -> usize {
    let mask: usize = unsafe { msg_send![sender, draggingSourceOperationMask] };
    mask & 1 // NSDragOperationCopy; never ask Finder to move or delete files
}

extern "C-unwind" fn prepare(_: &AnyObject, _: Sel, _: Id) -> Bool {
    Bool::YES
}

unsafe extern "C-unwind" fn perform(_: &AnyObject, _: Sel, sender: Id) -> Bool {
    let board: Id = unsafe { msg_send![sender, draggingPasteboard] };
    let files = unsafe { pasteboard_paths(board) };
    if files.is_empty() {
        return Bool::NO;
    }
    crate::incoming_paths(files, false);
    Bool::YES
}

fn drop_class() -> &'static AnyClass {
    static DROP_VIEW: OnceLock<&'static AnyClass> = OnceLock::new();
    DROP_VIEW.get_or_init(|| {
        let mut builder = ClassBuilder::new(c"RZipDropView", class!(NSView))
            .expect("Drop view class name is already in use");
        // NSDraggingDestination methods have the signatures declared in
        // AppKit/NSDragging.h (NSDragOperation is NSUInteger).
        unsafe {
            let dragging = entered as unsafe extern "C-unwind" fn(_, _, _) -> _;
            builder.add_method(sel!(draggingEntered:), dragging);
            builder.add_method(sel!(draggingUpdated:), dragging);
            builder.add_method(
                sel!(prepareForDragOperation:),
                prepare as extern "C-unwind" fn(_, _, _) -> _,
            );
            builder.add_method(
                sel!(performDragOperation:),
                perform as unsafe extern "C-unwind" fn(_, _, _) -> _,
            );
        }
        builder.register()
    })
}

/// Returns an owned (+1), unflipped NSView. Install as contentView on the
/// main thread and relinquish this reference once the window retains it.
pub unsafe fn backdrop(frame: NSRect) -> Id {
    unsafe {
        let view: Allocated<AnyObject> = msg_send![drop_class(), alloc];
        let view: Retained<AnyObject> = msg_send![view, initWithFrame: frame];
        let types = NSArray::from_slice(&[&*NSPasteboardTypeFileURL, &*NSFilenamesPboardType]);
        let _: () = msg_send![&*view, registerForDraggedTypes: &*types];
        Retained::into_raw(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_selectors_register_and_empty_service_request_returns_message() {
        objc2::rc::autoreleasepool(|_| unsafe {
            let mut builder = ClassBuilder::new(c"RZipInputTest", class!(NSObject)).unwrap();
            register(&mut builder);
            let delegate: Retained<AnyObject> = msg_send![builder.register(), new];
            let can_open: bool =
                msg_send![&*delegate, respondsToSelector: sel!(application:openURLs:)];
            assert!(can_open);
            let board: Id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
            let mut error = std::ptr::null_mut::<NSString>();
            let _: () = msg_send![&*delegate, compressWithRZip: board,
                userData: std::ptr::null_mut::<AnyObject>(), error: &raw mut error];
            let _: () = msg_send![board, releaseGlobally];
            assert!(!error.is_null());
        });
    }

    #[test]
    fn legacy_services_filenames_keep_the_whole_selection() {
        objc2::rc::autoreleasepool(|_| unsafe {
            let board: Id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
            assert!(!board.is_null());
            let first = NSString::from_str("/tmp/RZip test.zip");
            let second = NSString::from_str("/tmp/second 100%.7z");
            let files = NSArray::<NSString>::from_slice(&[&first, &second]);
            let types = NSArray::from_slice(&[&*NSFilenamesPboardType]);
            let _: isize =
                msg_send![board, declareTypes: &*types, owner: std::ptr::null_mut::<AnyObject>()];
            let ok: bool =
                msg_send![board, setPropertyList: &*files, forType: NSFilenamesPboardType];
            let paths = pasteboard_paths(board);
            let _: () = msg_send![board, releaseGlobally];
            assert!(ok);
            assert_eq!(
                paths,
                [
                    PathBuf::from(first.to_string()),
                    PathBuf::from(second.to_string())
                ]
            );
        });
    }

    #[test]
    fn private_services_pasteboard_keeps_the_whole_selection() {
        // A temporary, uniquely named board avoids touching the user's clipboard.
        objc2::rc::autoreleasepool(|_| unsafe {
            let board: Id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
            assert!(!board.is_null());
            let first = NSURL::from_file_path("/tmp/RZip test.zip").unwrap();
            let second = NSURL::from_file_path("/tmp/second 100%.7z").unwrap();
            let urls = NSArray::<NSURL>::from_slice(&[&first, &second]);
            let ok: bool = msg_send![board, writeObjects: &*urls];
            let paths = pasteboard_paths(board);
            let _: () = msg_send![board, releaseGlobally];
            assert!(ok);
            assert_eq!(paths, file_urls(&urls));
        });
    }

    #[test]
    fn finder_batch_keeps_order_and_decodes_only_local_files() {
        objc2::rc::autoreleasepool(|_| {
            let first = NSURL::from_file_path("/tmp/RZip test.zip").unwrap();
            let other = NSURL::from_file_path("/tmp/second 100%.7z").unwrap();
            let web =
                NSURL::URLWithString(&NSString::from_str("https://example.org/a.zip")).unwrap();
            let urls = NSArray::<NSURL>::from_slice(&[&first, &web, &other]);
            assert_eq!(
                file_urls(&urls),
                vec![
                    PathBuf::from("/tmp/RZip test.zip"),
                    PathBuf::from("/tmp/second 100%.7z"),
                ]
            );
        });
    }
}
