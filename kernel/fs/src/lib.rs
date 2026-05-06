pub mod memory;
pub mod router;
pub mod traits;
pub mod types;

pub use router::VfsRouter;
pub use traits::FileSystem;
pub use types::{FileMetadata, FileType, VfsError};
