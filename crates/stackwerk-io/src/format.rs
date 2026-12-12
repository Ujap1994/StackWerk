use std::fmt;

/// Image file formats StackWerk reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// TIFF and `BigTIFF`.
    Tiff,
    /// JPEG (JFIF/EXIF).
    Jpeg,
    /// PNG.
    Png,
    /// WebP (lossy and lossless).
    WebP,
    /// Camera RAW files and DNG, decoded with LibRaw.
    Raw,
}

/// File extensions of camera RAW formats (lower case).
pub const RAW_EXTENSIONS: &[&str] = &[
    "3fr", "ari", "arw", "bay", "cr2", "cr3", "crw", "dcr", "dng", "erf", "fff", "gpr", "iiq",
    "k25", "kdc", "mef", "mos", "mrw", "nef", "nrw", "orf", "pef", "raf", "raw", "rw2", "rwl",
    "sr2", "srf", "srw", "x3f",
];

impl Format {
    /// Detects the format from the first bytes of a file.
    #[must_use]
    pub fn detect(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [b'I', b'I', 42 | 43, 0, ..] | [b'M', b'M', 0, 42 | 43, ..] => Some(Self::Tiff),
            [0xFF, 0xD8, 0xFF, ..] => Some(Self::Jpeg),
            [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some(Self::Png),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => Some(Self::WebP),
            _ => None,
        }
    }

    /// `true` if a file extension (without the dot) belongs to a RAW format.
    #[must_use]
    pub fn is_raw_extension(extension: &str) -> bool {
        RAW_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
    }

    /// The usual name of the format.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tiff => "TIFF",
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::WebP => "WebP",
            Self::Raw => "RAW",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_formats_by_signature() {
        assert_eq!(Format::detect(b"II*\0rest"), Some(Format::Tiff));
        assert_eq!(Format::detect(b"MM\0*rest"), Some(Format::Tiff));
        assert_eq!(Format::detect(b"II+\0rest"), Some(Format::Tiff));
        assert_eq!(Format::detect(b"MM\0+rest"), Some(Format::Tiff));
        assert_eq!(
            Format::detect(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(Format::Jpeg)
        );
        assert_eq!(Format::detect(b"\x89PNG\r\n\x1a\nxx"), Some(Format::Png));
        assert_eq!(Format::detect(b"RIFF\0\0\0\0WEBPVP8 "), Some(Format::WebP));
        assert_eq!(Format::detect(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(Format::detect(b"GIF89a"), None);
        assert_eq!(Format::detect(b""), None);
    }

    #[test]
    fn names() {
        let names: Vec<String> = [
            Format::Tiff,
            Format::Jpeg,
            Format::Png,
            Format::WebP,
            Format::Raw,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(names, ["TIFF", "JPEG", "PNG", "WebP", "RAW"]);
    }

    #[test]
    fn knows_raw_extensions() {
        assert!(Format::is_raw_extension("ARW"));
        assert!(Format::is_raw_extension("dng"));
        assert!(Format::is_raw_extension("CR3"));
        assert!(!Format::is_raw_extension("tif"));
        assert!(!Format::is_raw_extension(""));
    }
}
