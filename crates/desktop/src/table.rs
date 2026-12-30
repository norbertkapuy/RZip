//! View-based archive list. AppKit requests only visible rows. The model stores
//! explicit choices, not controls, so scrolling never discards a selection.
use crate::settings::tr;
use engine::Entry;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ptr;
use std::sync::Arc;

type Id = *mut AnyObject;

#[derive(Default)]
struct Choices {
    paths: HashSet<String>,
    bytes: u64,
    directories: usize,
}

impl Choices {
    fn inherited(&self, path: &str) -> bool {
        self.directories != 0
            && path
                .match_indices('/')
                .any(|(i, _)| self.paths.contains(&path[..i]))
    }

    fn set(&mut self, entry: &Entry, checked: bool, entries: &[Entry]) {
        if self.inherited(&entry.name) {
            return;
        }
        let changed = if checked {
            self.paths.insert(entry.name.clone())
        } else {
            self.paths.remove(&entry.name)
        };
        if !changed {
            return;
        }
        // Direct selections inside a selected directory survive unchecking it.
        // Recompute only on directory clicks to avoid double-counting children.
        if entry.is_dir {
            if checked {
                self.directories += 1;
            } else {
                self.directories = self.directories.saturating_sub(1);
            }
            self.bytes = entries
                .iter()
                .filter(|child| {
                    !child.is_dir
                        && (self.paths.contains(&child.name) || self.inherited(&child.name))
                })
                .filter_map(|child| child.size)
                .fold(0, u64::saturating_add);
        } else if checked {
            self.bytes = self.bytes.saturating_add(entry.size.unwrap_or_default());
        } else {
            self.bytes = self.bytes.saturating_sub(entry.size.unwrap_or_default());
        }
    }
}

struct ArchiveTable {
    table: Retained<AnyObject>,
    entries: Arc<Vec<Entry>>,
    choices: Choices,
}

thread_local! {
    static TABLE: RefCell<Option<ArchiveTable>> = const { RefCell::new(None) };
}

fn display_size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut n = bytes as f64;
    let mut unit = "B";
    for label in ["kB", "MB", "GB", "TB", "PB", "EB"] {
        n /= 1000.0;
        unit = label;
        if n < 999.95 {
            break;
        }
    }
    format!("{n:.1}")
        .trim_end_matches(".0")
        .replace('.', tr(".", ","))
        + " "
        + unit
}

pub fn selected() -> HashSet<String> {
    TABLE.with_borrow(|slot| {
        slot.as_ref()
            .map(|t| t.choices.paths.clone())
            .unwrap_or_default()
    })
}

pub fn clear() {
    // Drop the table outside the RefCell borrow: AppKit may synchronously
    // request data as the old table detaches from its clip view.
    let old = TABLE.with_borrow_mut(Option::take);
    drop(old);
}

extern "C-unwind" fn number_of_rows(_: &AnyObject, _: Sel, table: Id) -> isize {
    TABLE.with_borrow(|slot| {
        slot.as_ref()
            .filter(|t| Retained::as_ptr(&t.table) == table)
            .map_or(0, |t| t.entries.len() as isize)
    })
}

extern "C-unwind" fn should_select(_: &AnyObject, _: Sel, _: Id, _: isize) -> Bool {
    // The checkbox, including its whole title, is the row's selection control.
    Bool::NO
}

extern "C-unwind" fn toggle(_: &AnyObject, _: Sel, button: Id) {
    // SAFETY: this selector is only sent by checkboxes created in row_view.
    let (row, checked) = unsafe {
        let row: isize = msg_send![button, tag];
        let value: isize = msg_send![button, state];
        (row, value != 0)
    };
    let update = TABLE.with_borrow_mut(|slot| {
        let t = slot.as_mut()?;
        let entry = t.entries.get(row as usize)?;
        t.choices.set(entry, checked, &t.entries);
        Some((
            t.choices.paths.len(),
            t.choices.bytes,
            entry.is_dir.then(|| t.table.clone()),
        ))
    });
    if let Some((count, bytes, reload)) = update {
        if let Some(table) = reload {
            // SAFETY: the retained view is an NSTableView on the main thread.
            unsafe {
                let _: () = msg_send![&*table, reloadData];
            }
        }
        crate::selection_changed(count, bytes);
    }
}

extern "C-unwind" fn row_view(this: &AnyObject, _: Sel, table: Id, column: Id, row: isize) -> Id {
    if column.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: both columns are created by install(). Each identifier has a
    // single kind of autoreleased view, including when AppKit reuses one.
    unsafe {
        let path_column: Id =
            msg_send![table, tableColumnWithIdentifier: &*NSString::from_str("entryName")];
        let path = column == path_column;
        let item = TABLE.with_borrow(|slot| {
            let t = slot
                .as_ref()
                .filter(|t| Retained::as_ptr(&t.table) == table)?;
            let entry = t.entries.get(row as usize)?;
            if path {
                let inherited = t.choices.inherited(&entry.name);
                let mut name = entry.name.replace(['\n', '\r', '\t'], " ");
                if entry.is_dir && !name.ends_with('/') {
                    name.push('/');
                }
                Some((
                    name,
                    inherited || t.choices.paths.contains(&entry.name),
                    inherited,
                ))
            } else {
                let text = if entry.is_dir {
                    tr("Folder", "Mappa").to_owned()
                } else {
                    entry
                        .size
                        .map(display_size)
                        .unwrap_or_else(|| "–".to_owned())
                };
                Some((text, false, false))
            }
        });
        let Some((text, checked, inherited)) = item else {
            return ptr::null_mut();
        };
        let text = NSString::from_str(&text);
        let identifier: Id = msg_send![column, identifier];
        let mut view: Id = msg_send![table, makeViewWithIdentifier:identifier, owner:this];
        if view.is_null() {
            if path {
                view = msg_send![class!(NSButton), checkboxWithTitle:&*text, target:this, action:sel!(toggleArchiveEntry:)];
                let _: () = msg_send![view, setAlignment:0isize];
                let _: () = msg_send![view, setLineBreakMode:5usize];
            } else {
                view = msg_send![class!(NSTextField), labelWithString:&*text];
                let _: () = msg_send![view, setAlignment:1isize];
                let color: Id = msg_send![class!(NSColor), secondaryLabelColor];
                let _: () = msg_send![view, setTextColor:color];
                let font: Id = msg_send![class!(NSFont), systemFontOfSize:12.0f64];
                let _: () = msg_send![view, setFont:font];
            }
            let _: () = msg_send![view, setIdentifier:identifier];
        }
        if path {
            let _: () = msg_send![view, setTitle:&*text];
            let _: () = msg_send![view, setToolTip:&*text];
            let _: () = msg_send![view, setTag:row];
            let _: () = msg_send![view, setState:checked as isize];
            let _: () = msg_send![view, setEnabled:Bool::new(!inherited)];
        } else {
            let _: () = msg_send![view, setStringValue:&*text];
        }
        view
    }
}

/// # Safety
/// Register once on the main AppKit delegate before constructing the table.
pub unsafe fn register(builder: &mut ClassBuilder) {
    unsafe {
        builder.add_method(
            sel!(numberOfRowsInTableView:),
            number_of_rows as extern "C-unwind" fn(_, _, _) -> _,
        );
        builder.add_method(
            sel!(tableView:viewForTableColumn:row:),
            row_view as extern "C-unwind" fn(_, _, _, _, _) -> _,
        );
        builder.add_method(
            sel!(tableView:shouldSelectRow:),
            should_select as extern "C-unwind" fn(_, _, _, _) -> _,
        );
        builder.add_method(
            sel!(toggleArchiveEntry:),
            toggle as extern "C-unwind" fn(_, _, _),
        );
    }
}

/// # Safety
/// Call on the main thread with a live NSView and the registered app delegate.
pub unsafe fn install(parent: Id, delegate: Id, frame: NSRect, entries: Arc<Vec<Entry>>) {
    unsafe {
        let scroll: Retained<AnyObject> =
            msg_send![msg_send![class!(NSScrollView), alloc], initWithFrame:frame];
        let _: () = msg_send![&*scroll, setHasVerticalScroller:Bool::YES];
        let _: () = msg_send![&*scroll, setAutohidesScrollers:Bool::YES];
        let _: () = msg_send![&*scroll, setWantsLayer:Bool::YES];
        let layer: Id = msg_send![&*scroll, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer, setCornerRadius:9.0f64];
            let _: () = msg_send![layer, setMasksToBounds:Bool::YES];
        }
        let viewport: NSSize = msg_send![&*scroll, contentSize];
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), viewport);
        let table: Retained<AnyObject> =
            msg_send![msg_send![class!(NSTableView), alloc], initWithFrame:rect];
        let _: () = msg_send![&*table, setHeaderView:ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![&*table, setStyle:1isize];
        let _: () = msg_send![&*table, setUsesAutomaticRowHeights:Bool::NO];
        let _: () = msg_send![&*table, setRowHeight:28.0f64];
        let _: () = msg_send![&*table, setIntercellSpacing:NSSize::new(9., 2.)];
        let _: () = msg_send![&*table, setUsesAlternatingRowBackgroundColors:Bool::YES];
        let _: () = msg_send![&*table, setSelectionHighlightStyle:-1isize];
        let _: () = msg_send![&*table, setAllowsColumnReordering:Bool::NO];
        let _: () = msg_send![&*table, setColumnAutoresizingStyle:5usize];
        let _: () = msg_send![&*table, setAutoresizingMask:2usize];
        let _: () = msg_send![&*table, setAccessibilityLabel:&*NSString::from_str(tr("Archive contents","Az archívum tartalma"))];
        for (idx, title, width) in [
            (0, "entryName", (viewport.width - 112.0).max(85.0)),
            (1, "entrySize", 85.0),
        ] {
            let name = NSString::from_str(title);
            let col: Retained<AnyObject> =
                msg_send![msg_send![class!(NSTableColumn), alloc], initWithIdentifier:&*name];
            let _: () = msg_send![&*col, setResizingMask:if idx==0 {1usize} else {0usize}];
            let _: () = msg_send![&*col, setWidth:width];
            let _: () = msg_send![&*table, addTableColumn:&*col];
        }
        let old = TABLE.with_borrow_mut(Option::take);
        let choices = old
            .filter(|t| Arc::ptr_eq(&t.entries, &entries))
            .map(|t| t.choices)
            .unwrap_or_default();
        TABLE.with_borrow_mut(|slot| {
            *slot = Some(ArchiveTable {
                table: table.clone(),
                entries,
                choices,
            })
        });
        let _: () = msg_send![&*table, setDelegate:delegate];
        let _: () = msg_send![&*table, setDataSource:delegate];
        let _: () = msg_send![&*scroll, setDocumentView:&*table];
        let _: () = msg_send![parent, addSubview:&*scroll];
        let _: () = msg_send![&*table, sizeLastColumnToFit];
        let _: () = msg_send![&*table, reloadData];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_selection_respects_folder_boundaries_at_scale() {
        let directory = Entry {
            name: "Átadás".into(),
            is_dir: true,
            size: None,
        };
        let mut rows = Vec::with_capacity(100_002);
        for i in 0..100_000 {
            rows.push(Entry {
                name: format!("Átadás/doc-{i}.txt"),
                is_dir: false,
                size: Some(12),
            });
        }
        rows.push(Entry {
            name: "Átadás-2/doc.txt".into(),
            is_dir: false,
            size: Some(55),
        });
        rows.push(directory.clone());
        let mut picked = Choices::default();
        picked.set(&directory, true, &rows);
        assert_eq!(picked.bytes, 1_200_000);
        assert_eq!(picked.paths.len(), 1);
        assert!(!picked.inherited("Átadás-2/doc.txt"));
        assert!(picked.inherited("Átadás/doc-99999.txt"));
        picked.set(&directory, false, &rows);
        assert_eq!(picked.bytes, 0);
    }

    #[test]
    fn nested_choices_never_double_count() {
        let rows: Vec<_> = [
            ("a", true, 0),
            ("a/b", true, 0),
            ("a/b/c", false, 42),
            ("ab", false, 7),
        ]
        .into_iter()
        .map(|(name, is_dir, size)| Entry {
            name: name.into(),
            is_dir,
            size: Some(size),
        })
        .collect();
        let mut picked = Choices::default();
        for (i, on, total) in [
            (3, true, 7),
            (2, true, 49),
            (1, true, 49),
            (0, true, 49),
            (0, false, 49),
            (1, false, 49),
            (2, false, 7),
        ] {
            picked.set(&rows[i], on, &rows);
            assert_eq!(picked.bytes, total);
        }
        assert_eq!(picked.paths, HashSet::from(["ab".into()]));
        assert_eq!(display_size(1_200_000), "1.2 MB");
    }
}
