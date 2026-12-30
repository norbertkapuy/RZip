//! Optional native updater, loaded only from the packaged app.
use super::*;
thread_local! {
    static BRIDGE:Cell<Id>=const{Cell::new(NIL)};
}
pub unsafe fn initialize() {
    let bundle: Id = msg_send![class!(NSBundle), mainBundle];
    let plugins: Id = msg_send![bundle, builtInPlugInsURL];
    if plugins.is_null() {
        return;
    }
    let url: Id = msg_send![plugins,URLByAppendingPathComponent:ns("Updates.bundle")];
    let plugin: Id = msg_send![class!(NSBundle),bundleWithURL:url];
    if plugin.is_null() {
        return;
    }
    let class: Id = msg_send![plugin, principalClass];
    if !class.is_null() {
        let bridge: Id = msg_send![class, new];
        BRIDGE.set(bridge);
    }
}
pub unsafe fn controller() -> Id {
    let b = BRIDGE.get();
    if b.is_null() {
        return NIL;
    }
    msg_send![b, controller]
}
pub unsafe fn working(active: bool) {
    let b = BRIDGE.get();
    if !b.is_null() {
        let _: () = msg_send![b,setWorking:active];
    }
}
pub unsafe fn mode() -> Option<usize> {
    let b = BRIDGE.get();
    if b.is_null() {
        return None;
    }
    let n: isize = msg_send![b, mode];
    Some(n as usize)
}
pub unsafe fn set_mode(n: usize) {
    let b = BRIDGE.get();
    if !b.is_null() {
        let _: () = msg_send![b,setMode:n as isize];
    }
}
