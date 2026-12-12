//! `stackwerk info`: the engine, or image files.

use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

use serde_json::{Value, json};
use stackwerk_core::EngineInfo;
use stackwerk_io::{Decoded, SourceColor, read};

use crate::CliError;

pub(crate) fn run(files: &[PathBuf], as_json: bool, out: &mut dyn Write) -> Result<(), CliError> {
    if files.is_empty() {
        out.write_all(engine_text(&EngineInfo::current(), as_json).as_bytes())?;
        return Ok(());
    }
    let mut reports = Vec::with_capacity(files.len());
    for file in files {
        let decoded = read(file)?;
        reports.push(file_report(file, &decoded));
    }
    let text = if as_json {
        format!("{:#}\n", Value::Array(reports))
    } else {
        reports.iter().map(file_text).collect::<String>()
    };
    out.write_all(text.as_bytes())?;
    Ok(())
}

fn engine_text(info: &EngineInfo, as_json: bool) -> String {
    if as_json {
        format!("{:#}\n", json!(info))
    } else {
        format!(
            "{} {}\nPlatform: {}-{}\nThreads:  {}\nBuild:    {}\nLibRaw:   {}\n",
            info.name,
            info.version,
            info.os,
            info.arch,
            info.threads,
            profile_name(info.debug),
            stackwerk_io::libraw_version(),
        )
    }
}

fn profile_name(debug: bool) -> &'static str {
    if debug { "debug" } else { "release" }
}

fn file_report(file: &std::path::Path, decoded: &Decoded) -> Value {
    let info = &decoded.info;
    let color = match info.color {
        SourceColor::LinearRec2020 => "linear Rec. 2020",
        SourceColor::Encoded if info.icc_profile.is_some() => "embedded ICC profile",
        SourceColor::Encoded => "assumed sRGB",
    };
    let camera = info.camera.as_ref().map(|camera| {
        json!({
            "make": camera.make,
            "model": camera.model,
            "lens": camera.lens,
            "iso": camera.iso,
            "shutter": camera.shutter,
            "aperture": camera.aperture,
            "focalLength": camera.focal_length,
        })
    });
    json!({
        "file": file.display().to_string(),
        "format": info.format.name(),
        "width": decoded.image.width(),
        "height": decoded.image.height(),
        "channels": decoded.image.channels(),
        "bitsPerSample": info.bits_per_sample,
        "float": info.float,
        "color": color,
        "orientation": info.orientation,
        "exif": info.exif.is_some(),
        "camera": camera,
    })
}

fn file_text(report: &Value) -> String {
    let mut text = format!("{}\n", report["file"].as_str().unwrap_or_default());
    let _ = writeln!(
        text,
        "  Format:      {} ({} bit{}, {} channels)",
        report["format"].as_str().unwrap_or_default(),
        report["bitsPerSample"],
        if report["float"] == true {
            " float"
        } else {
            ""
        },
        report["channels"],
    );
    let _ = writeln!(
        text,
        "  Size:        {} × {}",
        report["width"], report["height"]
    );
    let _ = writeln!(
        text,
        "  Color:       {}",
        report["color"].as_str().unwrap_or_default()
    );
    let _ = writeln!(text, "  Orientation: {} (applied)", report["orientation"]);
    if let Some(camera) = report["camera"].as_object() {
        let field = |name: &str| camera[name].as_str().unwrap_or_default().to_owned();
        let _ = writeln!(text, "  Camera:      {} {}", field("make"), field("model"));
        if !field("lens").is_empty() {
            let _ = writeln!(text, "  Lens:        {}", field("lens"));
        }
        let number = |name: &str| camera[name].as_f64().unwrap_or_default();
        let shutter = number("shutter");
        let exposure = if shutter > 0.0 && shutter < 1.0 {
            format!("1/{:.0} s", 1.0 / shutter)
        } else {
            format!("{shutter} s")
        };
        let _ = writeln!(
            text,
            "  Exposure:    {exposure} · f/{} · ISO {} · {} mm",
            number("aperture"),
            number("iso"),
            number("focalLength"),
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_names() {
        assert_eq!(profile_name(true), "debug");
        assert_eq!(profile_name(false), "release");
    }

    #[test]
    fn describes_camera_exposures() {
        let report = json!({
            "file": "a.dng", "format": "RAW", "bitsPerSample": 16, "float": false, "channels": 3,
            "width": 10, "height": 5, "color": "linear Rec. 2020", "orientation": 1,
            "camera": { "make": "Brand", "model": "Body", "lens": "", "iso": 100.0,
                        "shutter": 2.0, "aperture": 8.0, "focalLength": 105.0 }
        });
        let text = file_text(&report);
        assert!(
            text.contains("Exposure:    2 s · f/8 · ISO 100 · 105 mm"),
            "{text}"
        );
        assert!(!text.contains("Lens:"));
        let mut quick = report.clone();
        quick["camera"]["shutter"] = json!(0.004);
        quick["camera"]["lens"] = json!("Macro");
        let text = file_text(&quick);
        assert!(text.contains("1/250 s"), "{text}");
        assert!(text.contains("Lens:        Macro"), "{text}");
        let mut zero = report;
        zero["camera"]["shutter"] = json!(0.0);
        zero["float"] = json!(true);
        let text = file_text(&zero);
        assert!(text.contains("0 s"), "{text}");
        assert!(text.contains("16 bit float"), "{text}");
    }
}
