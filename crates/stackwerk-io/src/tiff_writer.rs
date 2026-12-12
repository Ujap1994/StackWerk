//! A small TIFF writer for files with custom tags (DNG). Little endian,
//! classic TIFF (offsets below 4 GiB).

use crate::{Format, IoError};

/// One TIFF directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) tag: u16,
    pub(crate) kind: u16,
    pub(crate) count: u32,
    pub(crate) bytes: Vec<u8>,
}

fn count(len: usize) -> u32 {
    u32::try_from(len).expect("tag values are small")
}

impl Entry {
    pub(crate) fn short(tag: u16, values: &[u16]) -> Self {
        Self {
            tag,
            kind: 3,
            count: count(values.len()),
            bytes: values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        }
    }

    pub(crate) fn long(tag: u16, values: &[u32]) -> Self {
        Self {
            tag,
            kind: 4,
            count: count(values.len()),
            bytes: values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        }
    }

    pub(crate) fn undefined(tag: u16, values: &[u8]) -> Self {
        Self {
            tag,
            kind: 7,
            count: count(values.len()),
            bytes: values.to_vec(),
        }
    }

    pub(crate) fn bytes(tag: u16, values: &[u8]) -> Self {
        Self {
            tag,
            kind: 1,
            count: count(values.len()),
            bytes: values.to_vec(),
        }
    }

    pub(crate) fn rational(tag: u16, values: &[(u32, u32)]) -> Self {
        Self {
            tag,
            kind: 5,
            count: count(values.len()),
            bytes: values
                .iter()
                .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
                .collect(),
        }
    }

    pub(crate) fn srational(tag: u16, values: &[(i32, i32)]) -> Self {
        Self {
            tag,
            kind: 10,
            count: count(values.len()),
            bytes: values
                .iter()
                .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
                .collect(),
        }
    }

    pub(crate) fn ascii(tag: u16, text: &str) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        Self {
            tag,
            kind: 2,
            count: count(bytes.len()),
            bytes,
        }
    }
}

/// Writes a TIFF: `blobs` first (their offsets are passed to `entries`), then
/// out-of-line values and one image directory.
///
/// # Errors
///
/// [`IoError::Encode`] if the file would exceed 4 GiB.
pub(crate) fn write(
    blobs: &[Vec<u8>],
    entries: impl FnOnce(&[u32]) -> Vec<Entry>,
) -> Result<Vec<u8>, IoError> {
    let too_large = || IoError::encode(Format::Tiff, "the file would exceed 4 GiB");
    let offset = |out: &Vec<u8>| u32::try_from(out.len()).map_err(|_| too_large());
    let mut out = b"II*\0\0\0\0\0".to_vec();
    let mut offsets = Vec::with_capacity(blobs.len());
    for blob in blobs {
        offsets.push(offset(&out)?);
        out.extend_from_slice(blob);
        if out.len() % 2 == 1 {
            out.push(0);
        }
    }
    let mut entries = entries(&offsets);
    entries.sort_by_key(|entry| entry.tag);
    let mut values = Vec::with_capacity(entries.len());
    for entry in &entries {
        if entry.bytes.len() > 4 {
            values.push(offset(&out)?);
            out.extend_from_slice(&entry.bytes);
            if out.len() % 2 == 1 {
                out.push(0);
            }
        } else {
            let mut inline = [0; 4];
            inline[..entry.bytes.len()].copy_from_slice(&entry.bytes);
            values.push(u32::from_le_bytes(inline));
        }
    }
    let ifd = offset(&out)?;
    out[4..8].copy_from_slice(&ifd.to_le_bytes());
    out.extend_from_slice(
        &u16::try_from(entries.len())
            .map_err(|_| too_large())?
            .to_le_bytes(),
    );
    for (entry, value) in entries.iter().zip(values) {
        out.extend_from_slice(&entry.tag.to_le_bytes());
        out.extend_from_slice(&entry.kind.to_le_bytes());
        out.extend_from_slice(&entry.count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_more_entries_than_a_directory_holds() {
        let error = write(&[], |_| vec![Entry::short(1, &[1]); 70_000]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot encode TIFF: the file would exceed 4 GiB"
        );
    }
}
