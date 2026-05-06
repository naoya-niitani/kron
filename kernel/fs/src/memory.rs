use crate::traits::FileSystem;
use crate::types::{FileMetadata, FileType, VfsError};
use std::collections::HashMap;

pub struct MemoryFs {
    files: HashMap<String, Vec<u8>>,
}

impl MemoryFs {
    pub fn new() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
}

impl FileSystem for MemoryFs {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| VfsError::NotFound(path.to_string()))
    }

    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        self.files.insert(path.to_string(), data.to_vec());
        Ok(())
    }

    fn list_dir(&self, _path: &str) -> Result<Vec<String>, VfsError> {
        // 簡易実装: すべてのファイルパスを返す
        Ok(self.files.keys().cloned().collect())
    }

    fn metadata(&self, path: &str) -> Result<FileMetadata, VfsError> {
        if let Some(data) = self.files.get(path) {
            Ok(FileMetadata {
                file_type: FileType::File,
                size: data.len(),
            })
        } else {
            Err(VfsError::NotFound(path.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::router::VfsRouter;

    #[test]
    fn test_memory_fs_directly() {
        let mut fs = MemoryFs::new();
        assert!(fs.write_file("/test.txt", b"hello").is_ok());
        assert_eq!(fs.read_file("/test.txt").unwrap(), b"hello");
    }

    #[test]
    fn test_vfs_router_with_memory_fs() {
        let mut router = VfsRouter::new();

        // "/tmp" に MemoryFs をマウント
        router.mount("/tmp", Box::new(MemoryFs::new()));

        // "/tmp/session.log" に書き込み
        let result = router.write_file("/tmp/session.log", b"kron os boot");
        assert!(result.is_ok());

        // 読み込みテスト
        let data = router.read_file("/tmp/session.log").unwrap();
        assert_eq!(data, b"kron os boot");

        // 存在しないマウントポイントへのアクセスはエラーになること
        let err = router.read_file("/home/user.txt").unwrap_err();
        match err {
            VfsError::NotFound(_) => (),
            _ => panic!("Expected NotFound error"),
        }
    }
}
