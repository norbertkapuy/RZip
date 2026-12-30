//! AppKit widgets. All AppKit calls in this module are confined to the main
//! thread. Stored handles refer to the current content view's retained children.
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject},
    sel,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::ptr;

pub type Id = *mut AnyObject;
pub const NIL: Id = ptr::null_mut();
pub const WIDTH: f64 = 516.;
pub fn ns(s: &str) -> Id {
    Retained::autorelease_ptr(NSString::from_str(s)).cast()
}
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub unsafe fn text(view: Id) -> String {
    let string: *const NSString = msg_send![view, stringValue];
    if string.is_null() {
        return String::new();
    }
    (*string).to_string()
}
pub unsafe fn set_text(view: Id, s: &str) {
    let _: () = msg_send![view,setStringValue: ns(s)];
}
pub unsafe fn index(view: Id) -> usize {
    let value: isize = msg_send![view, indexOfSelectedItem];
    value.max(0) as usize
}
pub unsafe fn button_title(view: Id, s: &str) {
    let _: () = msg_send![view,setTitle: ns(s)];
}
pub unsafe fn enabled(view: Id, on: bool) {
    let _: () = msg_send![view,setEnabled: on];
}
pub unsafe fn access(view: Id, s: &str) {
    let _: () = msg_send![view,setAccessibilityLabel: ns(s)];
}
unsafe fn bind(view: Id, target: Id, tag: isize) {
    let _: () = msg_send![view,setTarget:target];
    let _: () = msg_send![view,setAction:sel!(takeAction:)];
    let _: () = msg_send![view,setTag:tag];
}
pub unsafe fn release(view: Id) {
    drop(Retained::<AnyObject>::from_raw(view))
}
pub struct Canvas {
    pub view: Id,
    pub delegate: Id,
    pub height: f64,
}
impl Canvas {
    pub fn frame(&self, x: f64, top: f64, w: f64, h: f64) -> NSRect {
        rect(x, self.height - top - h, w, h)
    }
    unsafe fn add(&self, class: &AnyClass, frame: NSRect) -> Id {
        let v: Id = msg_send![class, alloc];
        let v: Id = msg_send![v,initWithFrame:frame];
        let _: () = msg_send![self.view,addSubview:v];
        release(v);
        v
    }
    unsafe fn attach(&self, v: Id, frame: NSRect) {
        let _: () = msg_send![v,setFrame:frame];
        let _: () = msg_send![self.view,addSubview:v];
    }
    pub unsafe fn label(&self, s: &str, x: f64, top: f64, w: f64, size: f64, weight: f64) -> Id {
        let v: Id = msg_send![class!(NSTextField), labelWithString:ns(s)];
        let f: Id = msg_send![class!(NSFont),systemFontOfSize:size,weight:weight];
        let _: () = msg_send![v,setFont:f];
        let _: () = msg_send![v,setLineBreakMode:5usize]; // Truncate in middle
        let _: () = msg_send![v,setMaximumNumberOfLines:1isize];
        self.attach(v, self.frame(x, top, w, size + 7.));
        v
    }
    pub unsafe fn muted(&self, s: &str, x: f64, t: f64, w: f64) -> Id {
        let v = self.label(s, x, t, w, 12., 0.);
        let c: Id = msg_send![class!(NSColor), secondaryLabelColor];
        let _: () = msg_send![v,setTextColor:c];
        v
    }
    pub unsafe fn row(&self, s: &str, t: f64) {
        self.label(s, 38., t + 11., 160., 13., 0.);
    }
    pub unsafe fn panel(&self, t: f64, h: f64) {
        let box_view = self.add(class!(NSBox), self.frame(21., t, WIDTH - 42., h));
        let fill: Id = msg_send![class!(NSColor), controlBackgroundColor];
        let border: Id = msg_send![class!(NSColor), separatorColor];
        let _: () = msg_send![box_view,setBoxType:4usize];
        let _: () = msg_send![box_view,setTitlePosition:0usize];
        let _: () = msg_send![box_view,setFillColor:fill];
        let _: () = msg_send![box_view,setBorderColor:border];
        let _: () = msg_send![box_view,setBorderWidth:0.5f64];
        let _: () = msg_send![box_view,setCornerRadius:13f64];
    }
    pub unsafe fn divider(&self, t: f64) {
        let b = self.add(class!(NSBox), self.frame(38., t - 2., WIDTH - 76., 5.));
        let _: () = msg_send![b,setBoxType:2usize];
    }
    pub unsafe fn button(&self, s: &str, tag: isize, x: f64, t: f64, w: f64) -> Id {
        let v: Id = msg_send![class!(NSButton),buttonWithTitle:ns(s),target:self.delegate,action:sel!(takeAction:)];
        let _: () = msg_send![v,setTag:tag];
        self.attach(v, self.frame(x, t, w, 32.));
        v
    }
    pub unsafe fn primary(&self, s: &str, tag: isize, x: f64, t: f64, w: f64) -> Id {
        let v = self.button(s, tag, x, t, w);
        let _: () = msg_send![v,setKeyEquivalent:ns("\r")];
        v
    }
    pub unsafe fn disclosure(&self, s: &str, expanded: bool, tag: isize, t: f64) {
        let v = self.button(s, tag, 22., t, 225.);
        let _: () = msg_send![v,setBordered:false];
        let _: () = msg_send![v,setAlignment:0isize];
        let symbol = if expanded {
            "chevron.down"
        } else {
            "chevron.right"
        };
        let img: Id = msg_send![class!(NSImage),imageWithSystemSymbolName:ns(symbol),accessibilityDescription:NIL];
        let _: () = msg_send![v,setImage:img];
        let _: () = msg_send![v,setImagePosition:2usize];
        let _: () = msg_send![v,setAccessibilityExpanded:expanded];
    }
    pub unsafe fn toggle(&self, s: &str, checked: bool, active: bool, tag: isize, t: f64) {
        let v = self.add(class!(NSSwitch), self.frame(WIDTH - 84., t + 6., 48., 29.));
        let _: () = msg_send![v,setState:isize::from(checked)];
        bind(v, self.delegate, tag);
        enabled(v, active);
        access(v, s);
        let l = self.label(s, 38., t + 11., 210., 13., 0.);
        if !active {
            let c: Id = msg_send![class!(NSColor), secondaryLabelColor];
            let _: () = msg_send![l,setTextColor:c];
        }
    }
    pub unsafe fn field(&self, s: &str, label: &str, secure: bool, x: f64, t: f64, w: f64) -> Id {
        let class = if secure {
            class!(NSSecureTextField)
        } else {
            class!(NSTextField)
        };
        let v = self.add(class, self.frame(x, t + 8., w, 24.));
        set_text(v, s);
        let _: () = msg_send![v,setBezelStyle:1usize];
        let _: () = msg_send![v,setUsesSingleLineMode:true];
        let _: () = msg_send![v,setAlignment:2isize];
        let _: () = msg_send![v,setPlaceholderString:ns(label)];
        access(v, label);
        v
    }
    pub unsafe fn popup(
        &self,
        titles: &[&str],
        i: usize,
        tag: isize,
        label: &str,
        t: f64,
        w: f64,
    ) -> Id {
        let v = self.add(
            class!(NSPopUpButton),
            self.frame(WIDTH - 34. - w, t + 5., w, 30.),
        );
        for s in titles {
            let _: () = msg_send![v,addItemWithTitle:ns(s)];
        }
        let _: () = msg_send![v,selectItemAtIndex:i as isize];
        if tag != 0 {
            bind(v, self.delegate, tag);
        }
        access(v, label);
        v
    }
    pub unsafe fn picture(&self, image: Id, x: f64, t: f64, size: f64) -> Id {
        let v = self.add(class!(NSImageView), self.frame(x, t, size, size));
        let _: () = msg_send![v,setImageScaling:3usize]; // scale proportionally up or down
        let _: () = msg_send![v,setImage:image];
        v
    }
    pub unsafe fn symbol(&self, name: &str, x: f64, t: f64, size: f64, success: bool) {
        let image: Id = msg_send![class!(NSImage),imageWithSystemSymbolName:ns(name),accessibilityDescription:NIL];
        let view = self.picture(image, x, t, size);
        let tint: Id = if success {
            msg_send![class!(NSColor), systemGreenColor]
        } else {
            msg_send![class!(NSColor), controlAccentColor]
        };
        let _: () = msg_send![view,setContentTintColor:tint];
    }
    pub unsafe fn header(&self, symbol: &str, title: &str, subtitle: &str) {
        self.symbol(symbol, 25., 11., 43., symbol == "checkmark.circle.fill");
        let v = self.label(title, 80., 10., WIDTH - 108., 19., 0.3);
        let _: () = msg_send![v,setToolTip:ns(title)];
        let width = if symbol == "folder.fill" {
            WIDTH - 228.
        } else {
            WIDTH - 108.
        };
        let line = self.muted(subtitle, 80., 36., width);
        let _: () = msg_send![line,setToolTip:ns(subtitle)];
    }
    pub unsafe fn progress(&self, t: f64) -> Id {
        let v = self.add(
            class!(NSProgressIndicator),
            self.frame(24., t, WIDTH - 48., 16.),
        );
        let _: () = msg_send![v,setIndeterminate:true];
        let _: () = msg_send![v,startAnimation:NIL];
        v
    }
}

#[test]
fn appkit_controls_provide_the_selectors_used_by_forms() {
    for (class, methods) in [
        (
            class!(NSButton),
            vec![
                sel!(setAccessibilityExpanded:),
                sel!(setImagePosition:),
                sel!(setTag:),
            ],
        ),
        (
            class!(NSSwitch),
            vec![sel!(setState:), sel!(setTag:), sel!(setAccessibilityLabel:)],
        ),
        (
            class!(NSTextField),
            vec![
                sel!(setUsesSingleLineMode:),
                sel!(setBezelStyle:),
                sel!(setMaximumNumberOfLines:),
            ],
        ),
        (
            class!(NSBox),
            vec![
                sel!(setBoxType:),
                sel!(setTitlePosition:),
                sel!(setFillColor:),
                sel!(setCornerRadius:),
            ],
        ),
        (
            class!(NSWindow),
            vec![
                sel!(recalculateKeyViewLoop),
                sel!(setTitlebarAppearsTransparent:),
                sel!(frameRectForContentRect:),
            ],
        ),
        (
            class!(NSImageView),
            vec![sel!(setContentTintColor:), sel!(setImageScaling:)],
        ),
        (
            class!(NSTableView),
            vec![
                sel!(tableColumnWithIdentifier:),
                sel!(setStyle:),
                sel!(setColumnAutoresizingStyle:),
            ],
        ),
    ] {
        for action in methods {
            assert!(
                class.instance_method(action).is_some(),
                "{class:?} {action:?}"
            );
        }
    }
}
