#[derive(Debug, Clone, PartialEq)]
pub enum VfsError {
    NotFound(String),
    PermissionDenied(String),
    NotADirectory(String),
    IoError(String),
    InvalidPath(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileType {
    File,
    Directory,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileMetadata {
    pub file_type: FileType,
    pub size: usize,
}
