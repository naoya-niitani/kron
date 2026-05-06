use crate::types::{FileMetadata, VfsError};

pub trait FileSystem {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError>;
    fn write_file(&mut self, path: &str, data: &[u8]) -> Result<(), VfsError>;
    fn list_dir(&self, path: &str) -> Result<Vec<String>, VfsError>;
    fn metadata(&self, path: &str) -> Result<FileMetadata, VfsError>;
}
