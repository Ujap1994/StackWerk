//! Compiles LibRaw (`third_party/libraw`, a Git submodule) and StackWerk's shim.
//!
//! The source list mirrors LibRaw's own `Makefile.dist`. Optional external
//! libraries (zlib, libjpeg, Little CMS, RawSpeed, DNG SDK) are not used.

use std::path::{Path, PathBuf};

/// LibRaw's library objects (from `LIB_OBJECTS` in `Makefile.dist`).
const SOURCES: &[&str] = &[
    "libraw_datastream",
    "libraw_c_api",
    "cameralist",
    "fuji_compressed",
    "crx",
    "pana8",
    "fp_dng",
    "decoders_libraw",
    "olympus14",
    "sonycc",
    "losslessjpeg",
    "unpack",
    "unpack_thumb",
    "rawspeed_glue",
    "dngsdk_glue",
    "colorconst",
    "utils_libraw",
    "init_close_utils",
    "decoder_info",
    "open",
    "phaseone_processing",
    "thumb_utils",
    "tiff_writer",
    "subtract_black",
    "postprocessing_utils",
    "dcraw_process",
    "raw2image",
    "mem_image",
    "x3f_utils_patched",
    "x3f_parse_process",
    "read_utils",
    "curves",
    "utils_dcraw",
    "colordata",
    "canon_600",
    "decoders_dcraw",
    "decoders_libraw_dcrdefs",
    "generic",
    "kodak_decoders",
    "dng",
    "smal",
    "load_mfbacks",
    "sony",
    "nikon",
    "samsung",
    "cr3_parser",
    "canon",
    "epson",
    "olympus",
    "leica",
    "fuji",
    "adobepano",
    "pentax",
    "p1",
    "makernotes",
    "exif_gps",
    "kodak",
    "tiff",
    "ciff",
    "mediumformat",
    "minolta",
    "identify_tools",
    "hasselblad_model",
    "normalize_model",
    "identify",
    "misc_parsers",
    "wblists",
    "postprocessing_aux",
    "postprocessing_utils_dcrdefs",
    "aspect_ratio",
    "misc_demosaic",
    "xtrans_demosaic",
    "ahd_demosaic",
    "dht_demosaic",
    "aahd_demosaic",
    "dcb_demosaic",
    "file_write",
    "ext_preprocess",
    "apply_profile",
];

fn find_source(src: &Path, name: &str) -> PathBuf {
    let file = format!("{name}.cpp");
    let direct = src.join(&file);
    if direct.exists() {
        return direct;
    }
    std::fs::read_dir(src)
        .expect("LibRaw sources are missing: run `git submodule update --init`")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join(&file))
        .find(|path| path.exists())
        .unwrap_or_else(|| panic!("LibRaw source {file} not found"))
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let libraw = manifest.join("../../third_party/libraw");
    let src = libraw.join("src");
    assert!(
        src.join("libraw_c_api.cpp").exists(),
        "LibRaw sources are missing: run `git submodule update --init`"
    );
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++14")
        .include(&libraw)
        .warnings(false)
        .define("LIBRAW_NODLL", None)
        .flag_if_supported("-w")
        .flag_if_supported("/w")
        .flag_if_supported("-Wno-narrowing");
    for name in SOURCES {
        build.file(find_source(&src, name));
    }
    build.file(manifest.join("shim/shim.cpp"));
    // LibRaw is always optimized: unoptimized demosaicing is unbearably slow.
    build.opt_level(2);
    build.compile("stackwerk_libraw");
    println!("cargo:rerun-if-changed=shim/shim.cpp");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=ws2_32");
    }
}
