use std::path::PathBuf;

use thiserror::Error;

use crate::Format;

/// Problems when reading or writing image files.
#[derive(Debug, Error)]
pub enum IoError {
    /// The file could not be read from disk.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The operating system's error.
        source: std::io::Error,
    },
    /// The data is not in a supported image format.
    #[error("unknown image format")]
    UnknownFormat,
    /// The file is damaged or not a valid image.
    #[error("damaged or unreadable {format} file: {message}")]
    Decode {
        /// The detected format.
        format: Format,
        /// What went wrong.
        message: String,
    },
    /// The file is valid, but uses a variant StackWerk does not read.
    #[error("unsupported {format} file: {message}")]
    Unsupported {
        /// The detected format.
        format: Format,
        /// The unsupported feature.
        message: String,
    },
    /// The image has more pixels than StackWerk accepts.
    #[error("the image is too large ({width} × {height} pixels)")]
    TooLarge {
        /// Width in pixels.
        width: usize,
        /// Height in pixels.
        height: usize,
    },
}

impl IoError {
    /// A [`IoError::Decode`] error from any displayable error.
    pub(crate) fn decode(format: Format, error: impl std::fmt::Display) -> Self {
        Self::Decode {
            format,
            message: error.to_string(),
        }
    }

    /// A [`IoError::Unsupported`] error.
    pub(crate) fn unsupported(format: Format, message: impl Into<String>) -> Self {
        Self::Unsupported {
            format,
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages() {
        let read = IoError::Read {
            path: PathBuf::from("a.tif"),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "gone"),
        };
        assert_eq!(read.to_string(), "cannot read a.tif: gone");
        assert_eq!(IoError::UnknownFormat.to_string(), "unknown image format");
        assert_eq!(
            IoError::decode(Format::Png, "bad CRC").to_string(),
            "damaged or unreadable PNG file: bad CRC"
        );
        assert_eq!(
            IoError::unsupported(Format::Tiff, "CMYK").to_string(),
            "unsupported TIFF file: CMYK"
        );
        assert_eq!(
            IoError::TooLarge {
                width: 3,
                height: 4
            }
            .to_string(),
            "the image is too large (3 × 4 pixels)"
        );
    }
}
