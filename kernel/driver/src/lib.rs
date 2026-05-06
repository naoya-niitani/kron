use fs::traits::FileSystem;
use fs::types::{FileMetadata, FileType, VfsError};
use wasm_bindgen::prelude::*;

// 🌟 1. Web層(JS)に実装してもらう関数のインターフェース定義 (FFI)
// 実際のJSモジュールのパス（バンドル時に解決される想定）
#[wasm_bindgen(raw_module = "./adapter.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    fn host_read_file(path: &str) -> Result<Vec<u8>, JsValue>;

    #[wasm_bindgen(catch)]
    fn host_write_file(path: &str, data: &[u8]) -> Result<(), JsValue>;

    #[wasm_bindgen(catch)]
    fn host_list_dir(path: &str) -> Result<js_sys::Array, JsValue>;

    #[wasm_bindgen(catch)]
    fn host_metadata(path: &str) -> Result<String, JsValue>;
}

// 🌟 2. Rust側で FileSystem トレイトを満たすラッパー構造体
pub struct JsFsDriver;

impl JsFsDriver {
    pub fn new() -> Self {
        Self
    }
}

// デフォルト実装も用意しておく
impl Default for JsFsDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl FileSystem for JsFsDriver {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        host_read_file(path).map_err(|e| VfsError::IoError(format!("{:?}", e)))
    }

    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        host_write_file(path, data).map_err(|e| VfsError::IoError(format!("{:?}", e)))
    }

    fn list_dir(&self, path: &str) -> Result<Vec<String>, VfsError> {
        let js_arr = host_list_dir(path).map_err(|e| VfsError::IoError(format!("{:?}", e)))?;

        let mut list = Vec::new();
        for i in 0..js_arr.length() {
            let item = js_arr.get(i);
            if let Some(s) = item.as_string() {
                list.push(s);
            }
        }
        Ok(list)
    }

    fn metadata(&self, path: &str) -> Result<FileMetadata, VfsError> {
        // 本来は JSON パースが必要ですが、今回は簡略化
        let _json_str = host_metadata(path).map_err(|e| VfsError::IoError(format!("{:?}", e)))?;

        Ok(FileMetadata {
            file_type: FileType::File,
            size: 0,
        })
    }
}
