use driver::JsFsDriver;
use fs::router::VfsRouter;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

// 🌟 WASM はシングルスレッドなので、OS のグローバル状態を thread_local で保持します
thread_local! {
    static VFS: RefCell<VfsRouter> = RefCell::new(VfsRouter::new());
}

#[wasm_bindgen]
pub fn init_os() {
    VFS.with(|vfs| {
        let mut router = vfs.borrow_mut();
        // OS 起動時に、"/var" 領域の処理を JS の FFI ドライバーに委譲 (マウント) する！
        router.mount("/var", Box::new(JsFsDriver::new()));
    });
}

// 🌟 Web側のターミナルからテストで叩くための システムコール
#[wasm_bindgen]
pub fn sys_write_file(path: &str, data: &[u8]) -> Result<(), JsValue> {
    VFS.with(|vfs| {
        vfs.borrow_mut()
            .write_file(path, data)
            .map_err(|e| JsValue::from_str(&format!("{:?}", e)))
    })
}

#[wasm_bindgen]
pub fn sys_read_file(path: &str) -> Result<Vec<u8>, JsValue> {
    VFS.with(|vfs| {
        vfs.borrow_mut()
            .read_file(path)
            .map_err(|e| JsValue::from_str(&format!("{:?}", e)))
    })
}
