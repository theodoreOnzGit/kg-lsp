use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use kg_core::model::PictureAddress;

#[derive(Debug)]
pub enum PictureError {
    Io(io::Error),
    UnsupportedAddress(PictureAddress),
}

impl fmt::Display for PictureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "picture I/O error: {err}"),
            Self::UnsupportedAddress(addr) => {
                write!(f, "address not supported by native client adapter: {}", addr.as_str())
            }
        }
    }
}

impl std::error::Error for PictureError {}

impl From<io::Error> for PictureError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Convert a `PictureAddress` into raw image bytes on native (`std`) targets.
/// Non-local variants (`IndexedDb`, `RemoteUrl`, `ContentUri`) are delegated
/// to their host shell (web JS glue or Android Kotlin wrapper).
pub fn load_picture_blob(address: &PictureAddress) -> Result<Vec<u8>, PictureError> {
    match address {
        PictureAddress::LocalFile { path } => Ok(fs::read(path)?),
        other => Err(PictureError::UnsupportedAddress(other.clone())),
    }
}

/// Write raw image bytes to a local file path and return its `PictureAddress`.
pub fn save_local_picture(path: &Path, blob: &[u8]) -> Result<PictureAddress, PictureError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, blob)?;
    Ok(PictureAddress::LocalFile {
        path: path.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_local_picture_blob() {
        let dir = std::env::temp_dir().join("kg_client_picture_test");
        let file = dir.join("sample.bin");
        let bytes = b"hello-picture-blob";

        let addr = save_local_picture(&file, bytes).expect("save should succeed");
        let loaded = load_picture_blob(&addr).expect("load should succeed");
        assert_eq!(loaded, bytes);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_non_local_picture_addresses_on_native() {
        let addr = PictureAddress::IndexedDb {
            key: "idb:123".to_string(),
        };
        assert!(matches!(
            load_picture_blob(&addr),
            Err(PictureError::UnsupportedAddress(_))
        ));
    }
}
