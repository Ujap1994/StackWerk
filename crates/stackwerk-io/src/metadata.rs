//! Metadata of stacked results: descriptive EXIF fields are copied from a
//! reference frame, the orientation is reset (pixels are already upright),
//! thumbnails and maker notes are dropped, StackWerk's processing details are
//! added as XMP, and personal fields can be stripped.

use std::fmt::Write as _;
use std::io::Cursor;

use exif::{Context, Field, In, Tag, Value};
use stackwerk_libraw::RawMetadata;

use crate::{OutputMetadata, SourceInfo};

/// What StackWerk did, recorded in the result's XMP.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProcessingInfo {
    /// The fusion method, for example `pyramid`.
    pub method: String,
    /// Method parameters as name–value pairs.
    pub parameters: Vec<(String, String)>,
    /// Number of frames in the stack.
    pub frame_count: usize,
}

/// Choices about which metadata to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MetadataPolicy {
    /// Removes GPS position, serial numbers and owner/artist names.
    pub strip_personal: bool,
}

/// Descriptive fields that are copied from the reference frame.
const DESCRIPTIVE: &[(Context, u16)] = &[
    (Context::Tiff, 0x010E), // ImageDescription
    (Context::Tiff, 0x010F), // Make
    (Context::Tiff, 0x0110), // Model
    (Context::Tiff, 0x0132), // DateTime
    (Context::Tiff, 0x8298), // Copyright
    (Context::Exif, 0x829A), // ExposureTime
    (Context::Exif, 0x829D), // FNumber
    (Context::Exif, 0x8822), // ExposureProgram
    (Context::Exif, 0x8827), // PhotographicSensitivity
    (Context::Exif, 0x8830), // SensitivityType
    (Context::Exif, 0x9000), // ExifVersion
    (Context::Exif, 0x9003), // DateTimeOriginal
    (Context::Exif, 0x9004), // DateTimeDigitized
    (Context::Exif, 0x9010), // OffsetTime
    (Context::Exif, 0x9011), // OffsetTimeOriginal
    (Context::Exif, 0x9012), // OffsetTimeDigitized
    (Context::Exif, 0x9201), // ShutterSpeedValue
    (Context::Exif, 0x9202), // ApertureValue
    (Context::Exif, 0x9204), // ExposureBiasValue
    (Context::Exif, 0x9205), // MaxApertureValue
    (Context::Exif, 0x9206), // SubjectDistance
    (Context::Exif, 0x9207), // MeteringMode
    (Context::Exif, 0x9208), // LightSource
    (Context::Exif, 0x9209), // Flash
    (Context::Exif, 0x920A), // FocalLength
    (Context::Exif, 0x9291), // SubSecTimeOriginal
    (Context::Exif, 0xA402), // ExposureMode
    (Context::Exif, 0xA403), // WhiteBalance
    (Context::Exif, 0xA405), // FocalLengthIn35mmFilm
    (Context::Exif, 0xA406), // SceneCaptureType
    (Context::Exif, 0xA40C), // SubjectDistanceRange
    (Context::Exif, 0xA432), // LensSpecification
    (Context::Exif, 0xA433), // LensMake
    (Context::Exif, 0xA434), // LensModel
];

/// Fields that identify a person, a device or a place.
const PERSONAL: &[(Context, u16)] = &[
    (Context::Tiff, 0x013B), // Artist
    (Context::Exif, 0xA430), // CameraOwnerName
    (Context::Exif, 0xA431), // BodySerialNumber
    (Context::Exif, 0xA435), // LensSerialNumber
];

fn keep(field: &Field, policy: MetadataPolicy) -> bool {
    let key = (field.tag.context(), field.tag.number());
    if field.ifd_num != In::PRIMARY {
        return false; // thumbnail directory
    }
    let personal = PERSONAL.contains(&key) || field.tag.context() == Context::Gps;
    DESCRIPTIVE.contains(&key) || (personal && !policy.strip_personal)
}

/// Parses raw EXIF data (TIFF structure, optionally with `Exif\0\0`).
fn parse(exif: &[u8]) -> Vec<Field> {
    let data = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    exif::Reader::new()
        .read_raw(data.to_vec())
        .map_or_else(|_| Vec::new(), |parsed| parsed.fields().cloned().collect())
}

/// The subject (focus) distance in meters from the EXIF `SubjectDistance`
/// field, if recorded. Unknown (0) and infinity (all bits set) give `None`.
#[must_use]
pub fn subject_distance(exif: &[u8]) -> Option<f64> {
    parse(exif)
        .iter()
        .filter(|field| field.tag.number() == 0x9206)
        .find_map(|field| match &field.value {
            Value::Rational(values) => values
                .first()
                .filter(|r| r.num != 0 && r.num != u32::MAX && r.denom != 0)
                .map(|r| f64::from(r.num) / f64::from(r.denom)),
            _ => None,
        })
}

/// Writes the kept fields as new EXIF data with orientation 1.
fn rewrite(fields: &[Field]) -> Option<Vec<u8>> {
    let orientation = Field {
        tag: Tag::Orientation,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![1]),
    };
    let mut writer = exif::experimental::Writer::new();
    writer.push_field(&orientation);
    for field in fields {
        writer.push_field(field);
    }
    let mut out = Cursor::new(Vec::new());
    writer.write(&mut out, true).ok()?;
    Some(out.into_inner())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// An XMP value for a field: rationals as `n/d`, numbers, trimmed text.
fn xmp_value(field: &Field) -> Option<String> {
    match &field.value {
        Value::Ascii(parts) => parts
            .first()
            .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
            .filter(|text| !text.is_empty()),
        Value::Rational(values) => values.first().map(|r| format!("{}/{}", r.num, r.denom)),
        Value::SRational(values) => values.first().map(|r| format!("{}/{}", r.num, r.denom)),
        Value::Short(values) => values.first().map(ToString::to_string),
        Value::Long(values) => values.first().map(ToString::to_string),
        _ => None,
    }
}

/// EXIF date `2026:01:02 03:04:05` → XMP date `2026-01-02T03:04:05`.
fn xmp_date(value: &str) -> String {
    match value.split_once(' ') {
        Some((date, time)) => format!("{}T{time}", date.replace(':', "-")),
        None => value.replace(':', "-"),
    }
}

/// XMP property for each copied field (namespace prefix and name).
fn xmp_name(field: &Field) -> Option<&'static str> {
    Some(match (field.tag.context(), field.tag.number()) {
        (Context::Tiff, 0x010F) => "tiff:Make",
        (Context::Tiff, 0x0110) => "tiff:Model",
        (Context::Exif, 0x829A) => "exif:ExposureTime",
        (Context::Exif, 0x829D) => "exif:FNumber",
        (Context::Exif, 0x8827) => "exifEX:PhotographicSensitivity",
        (Context::Exif, 0x9003) => "exif:DateTimeOriginal",
        (Context::Exif, 0x920A) => "exif:FocalLength",
        (Context::Exif, 0xA405) => "exif:FocalLengthIn35mmFilm",
        (Context::Exif, 0x9204) => "exif:ExposureBiasValue",
        (Context::Exif, 0xA433) => "exifEX:LensMake",
        (Context::Exif, 0xA434) => "exifEX:LensModel",
        (Context::Exif, 0xA430) => "exifEX:CameraOwnerName",
        (Context::Exif, 0xA431) => "exifEX:BodySerialNumber",
        (Context::Exif, 0xA435) => "exifEX:LensSerialNumber",
        (Context::Tiff, 0x013B) => "tiff:Artist",
        (Context::Tiff, 0x8298) => "tiff:Copyright",
        _ => return None,
    })
}

/// Builds the XMP packet.
fn xmp(fields: &[Field], camera: Option<&RawMetadata>, processing: &ProcessingInfo) -> String {
    let mut properties: Vec<(String, String)> = vec![
        (
            "xmp:CreatorTool".into(),
            concat!("StackWerk ", env!("CARGO_PKG_VERSION")).into(),
        ),
        ("tiff:Orientation".into(), "1".into()),
    ];
    for field in fields {
        if let (Some(name), Some(value)) = (xmp_name(field), xmp_value(field)) {
            let value = if name.starts_with("exif:DateTime") {
                xmp_date(&value)
            } else {
                value
            };
            properties.push((name.into(), value));
        }
    }
    if let Some(camera) = camera {
        let mut fallback = vec![
            ("tiff:Make", camera.make.clone()),
            ("tiff:Model", camera.model.clone()),
        ];
        if !camera.lens.is_empty() {
            fallback.push(("aux:Lens", camera.lens.clone()));
        }
        for (name, value) in fallback {
            let present = properties.iter().any(|(n, _)| n == name);
            if !present && !value.is_empty() {
                properties.push((name.into(), value));
            }
        }
    }
    properties.push(("stackwerk:Method".into(), processing.method.clone()));
    properties.push((
        "stackwerk:FrameCount".into(),
        processing.frame_count.to_string(),
    ));
    let parameters = processing
        .parameters
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
    properties.push(("stackwerk:Parameters".into(), parameters));

    let mut out = String::from(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\"\n \
         xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n \
         xmlns:tiff=\"http://ns.adobe.com/tiff/1.0/\"\n \
         xmlns:exif=\"http://ns.adobe.com/exif/1.0/\"\n \
         xmlns:exifEX=\"http://cipa.jp/exif/1.0/\"\n \
         xmlns:aux=\"http://ns.adobe.com/exif/1.0/aux/\"\n \
         xmlns:stackwerk=\"https://ujap1994.github.io/StackWerk/xmp/1.0/\"",
    );
    for (name, value) in properties {
        let _ = write!(out, "\n {name}=\"{}\"", escape(&value));
    }
    out.push_str("/>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    out
}

/// The metadata to write for a stacked result made from frames whose
/// `reference` is the reference frame.
#[must_use]
pub fn output_metadata(
    reference: Option<&SourceInfo>,
    processing: &ProcessingInfo,
    icc_profile: Option<Vec<u8>>,
    policy: MetadataPolicy,
) -> OutputMetadata {
    let fields: Vec<Field> = reference
        .and_then(|source| source.exif.as_deref())
        .map_or_else(Vec::new, parse)
        .into_iter()
        .filter(|field| keep(field, policy))
        .collect();
    let camera = reference.and_then(|source| source.camera.as_ref());
    OutputMetadata {
        icc_profile,
        exif: rewrite(&fields),
        xmp: Some(xmp(&fields, camera, processing)),
        camera: camera.cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TiffEntry, tiff_file};
    use crate::{Format, SourceColor};

    fn ascii(tag: Tag, text: &str) -> Field {
        Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Ascii(vec![text.as_bytes().to_vec()]),
        }
    }

    /// EXIF with descriptive, personal, GPS and thumbnail-like fields.
    fn camera_exif() -> Vec<u8> {
        let fields = [
            ascii(Tag::Make, "Maker"),
            ascii(Tag::Model, "Model <X>"),
            ascii(Tag::Artist, "Someone"),
            short(Tag::Orientation, 6),
            rational(Tag::ExposureTime, 1, 250),
            rational(Tag::FNumber, 8, 1),
            Field {
                tag: Tag::ExposureBiasValue,
                ifd_num: In::PRIMARY,
                value: Value::SRational(vec![(-1, 3).into()]),
            },
            short(Tag::PhotographicSensitivity, 800),
            ascii(Tag::DateTimeOriginal, "2026:01:02 03:04:05"),
            ascii(Tag::BodySerialNumber, "12345"),
            Field {
                tag: Tag::FocalLengthIn35mmFilm,
                ifd_num: In::PRIMARY,
                value: Value::Long(vec![105]),
            },
            ascii(Tag::ImageDescription, "   "),
            undefined(Tag::ExifVersion, b"0232"),
            undefined(Tag::MakerNote, &[1, 2, 3]),
            ascii(Tag::GPSLatitudeRef, "N"),
            rational(Tag::FocalLength, 105, 1),
            ascii(Tag::LensMake, "Lens Maker"),
            ascii(Tag::LensModel, "Macro 105"),
            ascii(Tag::CameraOwnerName, "Owner"),
            ascii(Tag::LensSerialNumber, "L-777"),
            ascii(Tag::Copyright, "Rights"),
            Field {
                tag: Tag::Make,
                ifd_num: In::THUMBNAIL,
                value: Value::Ascii(vec![b"Thumb".to_vec()]),
            },
        ];
        let mut writer = exif::experimental::Writer::new();
        for field in &fields {
            writer.push_field(field);
        }
        let mut out = Cursor::new(Vec::new());
        writer.write(&mut out, false).unwrap();
        out.into_inner()
    }

    fn short(tag: Tag, value: u16) -> Field {
        Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Short(vec![value]),
        }
    }

    fn rational(tag: Tag, num: u32, denom: u32) -> Field {
        Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Rational(vec![(num, denom).into()]),
        }
    }

    fn undefined(tag: Tag, bytes: &[u8]) -> Field {
        Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Undefined(bytes.to_vec(), 0),
        }
    }

    fn source(exif: Option<Vec<u8>>, camera: Option<RawMetadata>) -> SourceInfo {
        SourceInfo {
            format: Format::Jpeg,
            bits_per_sample: 8,
            float: false,
            had_alpha: false,
            icc_profile: None,
            exif,
            orientation: 6,
            color: SourceColor::Encoded,
            camera,
        }
    }

    fn processing() -> ProcessingInfo {
        ProcessingInfo {
            method: "pyramid".into(),
            parameters: vec![
                ("radius".into(), "3".into()),
                ("smoothing".into(), "2".into()),
            ],
            frame_count: 60,
        }
    }

    fn tags(exif: &[u8]) -> Vec<(Tag, String)> {
        parse(exif)
            .iter()
            .map(|f| (f.tag, f.display_value().to_string()))
            .collect()
    }

    #[test]
    fn copies_descriptive_fields_and_resets_orientation() {
        let reference = source(Some(camera_exif()), None);
        let meta = output_metadata(
            Some(&reference),
            &processing(),
            Some(b"icc".to_vec()),
            MetadataPolicy::default(),
        );
        let copied = tags(meta.exif.as_deref().unwrap());
        assert!(copied.contains(&(Tag::Orientation, "row 0 at top and column 0 at left".into())));
        assert!(copied.iter().any(|(tag, _)| *tag == Tag::Make));
        assert!(copied.iter().any(|(tag, _)| *tag == Tag::BodySerialNumber));
        assert!(copied.iter().any(|(tag, _)| *tag == Tag::GPSLatitudeRef));
        assert!(!copied.iter().any(|(tag, _)| *tag == Tag::MakerNote));
        assert_eq!(
            copied.iter().filter(|(tag, _)| *tag == Tag::Make).count(),
            1
        );
        assert_eq!(meta.icc_profile.as_deref(), Some(&b"icc"[..]));

        let xmp = meta.xmp.unwrap();
        assert!(xmp.contains("tiff:Make=\"Maker\""));
        assert!(xmp.contains("tiff:Model=\"Model &lt;X&gt;\""));
        assert!(xmp.contains("exif:ExposureTime=\"1/250\""));
        assert!(xmp.contains("exif:ExposureBiasValue=\"-1/3\""));
        assert!(xmp.contains("exifEX:PhotographicSensitivity=\"800\""));
        assert!(xmp.contains("exif:FocalLengthIn35mmFilm=\"105\""));
        assert!(xmp.contains("exif:DateTimeOriginal=\"2026-01-02T03:04:05\""));
        assert!(xmp.contains("exifEX:BodySerialNumber=\"12345\""));
        assert!(xmp.contains("tiff:Artist=\"Someone\""));
        assert!(xmp.contains("exif:FocalLength=\"105/1\""));
        assert!(xmp.contains("exifEX:LensMake=\"Lens Maker\""));
        assert!(xmp.contains("exifEX:CameraOwnerName=\"Owner\""));
        assert!(xmp.contains("exifEX:LensSerialNumber=\"L-777\""));
        assert!(xmp.contains("stackwerk:Method=\"pyramid\""));
        assert!(xmp.contains("stackwerk:FrameCount=\"60\""));
        assert!(xmp.contains("stackwerk:Parameters=\"radius=3; smoothing=2\""));
        assert!(xmp.contains("tiff:Orientation=\"1\""));
    }

    #[test]
    fn strips_personal_fields() {
        let reference = source(Some(camera_exif()), None);
        let policy = MetadataPolicy {
            strip_personal: true,
        };
        let meta = output_metadata(Some(&reference), &processing(), None, policy);
        let copied = tags(meta.exif.as_deref().unwrap());
        for personal in [Tag::Artist, Tag::BodySerialNumber, Tag::GPSLatitudeRef] {
            assert!(
                !copied.iter().any(|(tag, _)| *tag == personal),
                "{personal}"
            );
        }
        let xmp = meta.xmp.unwrap();
        for personal in ["Someone", "12345", "Owner", "L-777"] {
            assert!(!xmp.contains(personal), "{personal}");
        }
        assert!(xmp.contains("exifEX:LensModel=\"Macro 105\""));
        assert!(xmp.contains("tiff:Copyright=\"Rights\""));
        assert!(xmp.contains("tiff:Make=\"Maker\""));
    }

    #[test]
    fn falls_back_to_camera_facts_of_raw_files() {
        let camera = RawMetadata {
            make: "Brand".into(),
            model: "Body".into(),
            lens: "105mm Macro".into(),
            ..RawMetadata::default()
        };
        let meta = output_metadata(
            Some(&source(None, Some(camera.clone()))),
            &processing(),
            None,
            MetadataPolicy::default(),
        );
        let xmp = meta.xmp.unwrap();
        assert!(xmp.contains("tiff:Make=\"Brand\""));
        assert!(xmp.contains("aux:Lens=\"105mm Macro\""));
        assert_eq!(meta.camera, Some(camera));
        let only_orientation = tags(meta.exif.as_deref().unwrap());
        assert_eq!(only_orientation.len(), 1);

        // EXIF wins over LibRaw's facts; an empty lens is skipped.
        let no_lens = RawMetadata {
            make: "Other".into(),
            lens: String::new(),
            ..RawMetadata::default()
        };
        let meta = output_metadata(
            Some(&source(Some(camera_exif()), Some(no_lens))),
            &processing(),
            None,
            MetadataPolicy::default(),
        );
        let xmp = meta.xmp.unwrap();
        assert!(xmp.contains("tiff:Make=\"Maker\""));
        assert!(!xmp.contains("Other"));
        assert!(!xmp.contains("aux:Lens"));

        // Empty camera facts add nothing.
        let empty = RawMetadata::default();
        let meta = output_metadata(
            Some(&source(None, Some(empty))),
            &processing(),
            None,
            MetadataPolicy::default(),
        );
        assert!(!meta.xmp.unwrap().contains("tiff:Make"));
    }

    #[test]
    fn works_without_a_reference_or_with_damaged_exif() {
        let meta = output_metadata(
            None,
            &ProcessingInfo::default(),
            None,
            MetadataPolicy::default(),
        );
        assert!(meta.xmp.unwrap().contains("stackwerk:FrameCount=\"0\""));
        let damaged = source(Some(b"Exif\0\0garbage".to_vec()), None);
        let meta = output_metadata(
            Some(&damaged),
            &processing(),
            None,
            MetadataPolicy::default(),
        );
        assert_eq!(tags(meta.exif.as_deref().unwrap()).len(), 1);
    }

    #[test]
    fn writer_failures_mean_no_exif() {
        // A field whose value type does not fit its tag cannot be written.
        let bad = Field {
            tag: Tag::ExifVersion,
            ifd_num: In::PRIMARY,
            value: Value::Unknown(0xFFFF, 1, 0),
        };
        assert_eq!(rewrite(&[bad]), None);
        let file = tiff_file(&[], |_| vec![TiffEntry::short(0x0112, &[3])]);
        assert_eq!(parse(&file).len(), 1);
    }

    #[test]
    fn results_are_upright_with_the_reference_metadata() {
        let reference = source(Some(camera_exif()), None);
        let meta = output_metadata(
            Some(&reference),
            &processing(),
            None,
            MetadataPolicy::default(),
        );
        let image = stackwerk_core::Image::new(16, 8, 3).unwrap();
        let format = crate::OutputFormat::Jpeg {
            quality: 90,
            subsampling: crate::Subsampling::Full,
        };
        let decoded = crate::decode(&crate::encode(&image, format, &meta).unwrap()).unwrap();
        assert_eq!(decoded.info.orientation, 1);
        assert_eq!((decoded.image.width(), decoded.image.height()), (16, 8));
        assert!(
            tags(decoded.info.exif.as_deref().unwrap())
                .iter()
                .any(|(tag, _)| *tag == Tag::Make)
        );
    }

    #[test]
    fn helpers() {
        assert_eq!(xmp_date("2026:12:12"), "2026-12-12");
        assert_eq!(escape("a&b\"c"), "a&amp;b&quot;c");
        let float = Field {
            tag: Tag::FNumber,
            ifd_num: In::PRIMARY,
            value: Value::Float(vec![8.0]),
        };
        assert_eq!(xmp_value(&float), None);
        let unknown = Field {
            tag: Tag::ImageUniqueID,
            ifd_num: In::PRIMARY,
            value: Value::Ascii(vec![b"x".to_vec()]),
        };
        assert_eq!(xmp_name(&unknown), None);
        let empty_rational = Field {
            tag: Tag::FNumber,
            ifd_num: In::PRIMARY,
            value: Value::Rational(vec![]),
        };
        assert_eq!(xmp_value(&empty_rational), None);
    }

    #[test]
    fn reads_the_subject_distance() {
        let exif = |entry: TiffEntry| tiff_file(&[], move |_| vec![entry]);
        assert_eq!(
            subject_distance(&exif(TiffEntry::rational(0x9206, &[(37, 100)]))),
            Some(0.37)
        );
        assert_eq!(
            subject_distance(&exif(TiffEntry::rational(0x9206, &[(0, 1)]))),
            None
        );
        assert_eq!(
            subject_distance(&exif(TiffEntry::rational(0x9206, &[(u32::MAX, 1)]))),
            None
        );
        assert_eq!(
            subject_distance(&exif(TiffEntry::rational(0x9206, &[(1, 0)]))),
            None
        );
        assert_eq!(
            subject_distance(&exif(TiffEntry::short(0x9206, &[3]))),
            None
        );
        assert_eq!(
            subject_distance(&exif(TiffEntry::short(0x0112, &[1]))),
            None
        );
        assert_eq!(subject_distance(b"garbage"), None);
    }
}
