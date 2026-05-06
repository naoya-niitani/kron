use crate::traits::FileSystem;
use crate::types::{FileMetadata, VfsError};
use std::collections::HashMap;

pub struct VfsRouter {
    // "/var" -> LocalFs などのマッピング
    mounts: HashMap<String, Box<dyn FileSystem>>,
}

impl VfsRouter {
    pub fn new() -> Self {
        Self {
            mounts: HashMap::new(),
        }
    }

    pub fn mount(&mut self, path: &str, fs: Box<dyn FileSystem>) {
        // 末尾の "/" は削除して正規化
        let normalized = path.trim_end_matches('/').to_string();
        self.mounts.insert(normalized, fs);
    }

    /// パスから「担当するFileSystem」と「マウントポイント以下の相対パス」を分離する
    fn resolve(&mut self, path: &str) -> Result<(&mut Box<dyn FileSystem>, String), VfsError> {
        let mut best_match = String::new();
        let mut max_len = 0;

        for mount_point in self.mounts.keys() {
            if path.starts_with(mount_point) && mount_point.len() > max_len {
                best_match = mount_point.clone();
                max_len = mount_point.len();
            }
        }

        if best_match.is_empty() {
            return Err(VfsError::NotFound(format!("No mount point for {}", path)));
        }

        let relative_path = path[max_len..].to_string();
        let relative_path = if relative_path.is_empty() {
            "/".to_string()
        } else {
            relative_path
        };

        // mutable な参照を返す
        let fs = self.mounts.get_mut(&best_match).unwrap();
        Ok((fs, relative_path))
    }

    // --- I/O API ---

    pub fn read_file(&mut self, path: &str) -> Result<Vec<u8>, VfsError> {
        let (fs, rel_path) = self.resolve(path)?;
        fs.read_file(&rel_path)
    }

    pub fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        let (fs, rel_path) = self.resolve(path)?;
        fs.write_file(&rel_path, data)
    }

    pub fn list_dir(&mut self, path: &str) -> Result<Vec<String>, VfsError> {
        let (fs, rel_path) = self.resolve(path)?;
        fs.list_dir(&rel_path)
    }

    pub fn metadata(&mut self, path: &str) -> Result<FileMetadata, VfsError> {
        let (fs, rel_path) = self.resolve(path)?;
        fs.metadata(&rel_path)
    }
}
