//! Color management of the StackWerk engine, built on Little CMS.
//!
//! Every frame is converted into the **working space**: linear light with
//! Rec. 2020 primaries and a D65 white point. Wide primaries keep saturated
//! colors (flowers, insect shells) intact, and linear light makes blending
//! physically correct. Results are converted to the chosen output space at
//! export time.

mod delta_e;

use lcms2::{
    CIExyY, CIExyYTRIPLE, DisallowCache, Flags, GlobalContext, Intent, PixelFormat, Profile,
    ToneCurve, Transform,
};
use rayon::prelude::*;
use stackwerk_core::Image;
use thiserror::Error;

pub use delta_e::{Lab, delta_e_2000};

/// Color problems.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ColorError {
    /// An ICC profile could not be read or used.
    #[error("unusable color profile: {0}")]
    Profile(String),
    /// The image's channel count does not fit the conversion.
    #[error("{0} channels cannot be color managed (expected 1 or 3)")]
    Channels(usize),
}

fn profile_error(error: impl std::fmt::Display) -> ColorError {
    ColorError::Profile(error.to_string())
}

/// Named color spaces StackWerk can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorSpace {
    /// sRGB (IEC 61966-2-1): the web and most screens.
    Srgb,
    /// Display P3: wide-gamut screens.
    DisplayP3,
    /// A space with the primaries and gamma of Adobe RGB (1998).
    AdobeRgbCompatible,
    /// ProPhoto RGB (ROMM RGB): very wide gamut for editing.
    ProPhoto,
    /// Linear Rec. 2020: StackWerk's working space.
    LinearRec2020,
}

const D65: CIExyY = CIExyY {
    x: 0.3127,
    y: 0.3290,
    Y: 1.0,
};
const D50: CIExyY = CIExyY {
    x: 0.3457,
    y: 0.3585,
    Y: 1.0,
};

const fn primaries(r: (f64, f64), g: (f64, f64), b: (f64, f64)) -> CIExyYTRIPLE {
    CIExyYTRIPLE {
        Red: CIExyY {
            x: r.0,
            y: r.1,
            Y: 1.0,
        },
        Green: CIExyY {
            x: g.0,
            y: g.1,
            Y: 1.0,
        },
        Blue: CIExyY {
            x: b.0,
            y: b.1,
            Y: 1.0,
        },
    }
}

/// The sRGB tone curve (IEC 61966-2-1) as ICC parametric curve type 4.
fn srgb_curve() -> ToneCurve {
    ToneCurve::new_parametric(4, &[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045])
        .expect("valid parametric curve")
}

impl ColorSpace {
    /// Every color space, in menu order.
    pub const ALL: [Self; 5] = [
        Self::Srgb,
        Self::DisplayP3,
        Self::AdobeRgbCompatible,
        Self::ProPhoto,
        Self::LinearRec2020,
    ];

    /// A short, stable identifier (`srgb`, `display-p3`, …).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::DisplayP3 => "display-p3",
            Self::AdobeRgbCompatible => "adobe-rgb-compatible",
            Self::ProPhoto => "prophoto",
            Self::LinearRec2020 => "linear-rec2020",
        }
    }

    /// Looks a color space up by its [`id`](Self::id).
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|space| space.id() == id)
    }

    /// White point, primaries and tone curve.
    fn definition(self) -> (CIExyY, CIExyYTRIPLE, ToneCurve) {
        match self {
            Self::Srgb => (
                D65,
                primaries((0.64, 0.33), (0.30, 0.60), (0.15, 0.06)),
                srgb_curve(),
            ),
            Self::DisplayP3 => (
                D65,
                primaries((0.680, 0.320), (0.265, 0.690), (0.150, 0.060)),
                srgb_curve(),
            ),
            Self::AdobeRgbCompatible => (
                D65,
                primaries((0.64, 0.33), (0.21, 0.71), (0.15, 0.06)),
                ToneCurve::new(563.0 / 256.0),
            ),
            Self::ProPhoto => (
                D50,
                primaries((0.7347, 0.2653), (0.1596, 0.8404), (0.0366, 0.0001)),
                ToneCurve::new(1.8),
            ),
            Self::LinearRec2020 => (
                D65,
                primaries((0.708, 0.292), (0.170, 0.797), (0.131, 0.046)),
                ToneCurve::new(1.0),
            ),
        }
    }

    /// The RGB profile.
    fn rgb_profile(self) -> Profile {
        let (white, primaries, curve) = self.definition();
        Profile::new_rgb(&white, &primaries, &[&curve, &curve, &curve]).expect("valid RGB profile")
    }

    /// The matching gray profile (same white point and tone curve).
    fn gray_profile(self) -> Profile {
        let (white, _, curve) = self.definition();
        Profile::new_gray(&white, &curve).expect("valid gray profile")
    }

    /// The ICC profile to embed in files (RGB or gray).
    ///
    /// # Panics
    ///
    /// Never: StackWerk's own profiles always serialize.
    #[must_use]
    pub fn icc(self, gray: bool) -> Vec<u8> {
        let profile = if gray {
            self.gray_profile()
        } else {
            self.rgb_profile()
        };
        profile.icc().expect("profiles can be serialized")
    }
}

/// How the values of a decoded frame relate to light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceProfile {
    /// Already linear Rec. 2020 (RAW files).
    LinearRec2020,
    /// Described by an embedded ICC profile.
    Icc(Vec<u8>),
    /// No profile: assumed to be sRGB.
    AssumedSrgb,
}

impl SourceProfile {
    /// The embedded profile if there is one, otherwise sRGB.
    #[must_use]
    pub fn from_icc(icc: Option<&[u8]>) -> Self {
        icc.map_or(Self::AssumedSrgb, |bytes| Self::Icc(bytes.to_vec()))
    }
}

/// Where to convert a result to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputProfile {
    /// A named color space.
    Space(ColorSpace),
    /// The source frames' own ICC profile.
    Icc(Vec<u8>),
}

/// Converts `image` (1 or 3 channels) with an lcms transform.
/// Pixels per block of a conversion.
const BLOCK: usize = 1 << 14;

/// Converts between two profiles. Blocks of pixels are converted in
/// parallel (a transform without cache may be shared between threads; float
/// transforms do not use the cache anyway), straight from and into planes.
fn convert(image: &Image, from: &Profile, to: &Profile) -> Result<Image, ColorError> {
    let pixels = image.pixel_count();
    let planes: Vec<Vec<f32>> = if image.channels() == 1 {
        let transform: Transform<f32, f32, GlobalContext, DisallowCache> =
            Transform::new_flags_context(
                GlobalContext::new(),
                from,
                PixelFormat::GRAY_FLT,
                to,
                PixelFormat::GRAY_FLT,
                Intent::RelativeColorimetric,
                Flags::NO_CACHE,
            )
            .map_err(profile_error)?;
        let mut out = vec![0.0; pixels];
        out.par_chunks_mut(BLOCK)
            .zip(image.plane(0).par_chunks(BLOCK))
            .for_each(|(out, input)| transform.transform_pixels(input, out));
        vec![out]
    } else {
        let transform: Transform<[f32; 3], [f32; 3], GlobalContext, DisallowCache> =
            Transform::new_flags_context(
                GlobalContext::new(),
                from,
                PixelFormat::RGB_FLT,
                to,
                PixelFormat::RGB_FLT,
                Intent::RelativeColorimetric,
                Flags::NO_CACHE,
            )
            .map_err(profile_error)?;
        let source = [image.plane(0), image.plane(1), image.plane(2)];
        let mut out: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0.0; pixels]);
        let [r, g, b] = &mut out;
        (
            r.par_chunks_mut(BLOCK),
            g.par_chunks_mut(BLOCK),
            b.par_chunks_mut(BLOCK),
        )
            .into_par_iter()
            .enumerate()
            .for_each_init(
                || (Vec::with_capacity(BLOCK), vec![[0.0; 3]; BLOCK]),
                |(input, output), (block, (r, g, b))| {
                    let start = block * BLOCK;
                    input.clear();
                    input.extend(
                        (start..start + r.len())
                            .map(|i| [source[0][i], source[1][i], source[2][i]]),
                    );
                    let output = &mut output[..r.len()];
                    transform.transform_pixels(input, output);
                    for (j, rgb) in output.iter().enumerate() {
                        (r[j], g[j], b[j]) = (rgb[0], rgb[1], rgb[2]);
                    }
                },
            );
        out.into()
    };
    Ok(Image::from_planes(image.width(), image.height(), planes).expect("same size as the input"))
}

fn check_channels(image: &Image) -> Result<bool, ColorError> {
    match image.channels() {
        1 => Ok(true),
        3 => Ok(false),
        other => Err(ColorError::Channels(other)),
    }
}

fn icc_profile(bytes: &[u8]) -> Result<Profile, ColorError> {
    Profile::new_icc(bytes).map_err(profile_error)
}

/// Converts a decoded frame into the linear working space.
///
/// # Errors
///
/// [`ColorError::Channels`] for channel counts other than 1 or 3,
/// [`ColorError::Profile`] for unreadable or mismatching ICC profiles.
pub fn to_working(image: &Image, source: &SourceProfile) -> Result<Image, ColorError> {
    let gray = check_channels(image)?;
    let working = if gray {
        ColorSpace::LinearRec2020.gray_profile()
    } else {
        ColorSpace::LinearRec2020.rgb_profile()
    };
    match source {
        SourceProfile::LinearRec2020 => Ok(image.clone()),
        SourceProfile::Icc(bytes) => convert(image, &icc_profile(bytes)?, &working),
        SourceProfile::AssumedSrgb => {
            let srgb = if gray {
                ColorSpace::Srgb.gray_profile()
            } else {
                ColorSpace::Srgb.rgb_profile()
            };
            convert(image, &srgb, &working)
        }
    }
}

/// As [`to_working`], but takes the frame: a frame that is already in the
/// working space is returned as it is, without a copy.
///
/// # Errors
///
/// As [`to_working`].
pub fn into_working(image: Image, source: &SourceProfile) -> Result<Image, ColorError> {
    if matches!(source, SourceProfile::LinearRec2020) {
        check_channels(&image)?;
        return Ok(image);
    }
    to_working(&image, source)
}

/// Converts a working-space image to the output space. Returns the converted
/// image and the ICC profile to embed.
///
/// # Errors
///
/// As [`to_working`].
pub fn from_working(image: &Image, output: &OutputProfile) -> Result<(Image, Vec<u8>), ColorError> {
    let gray = check_channels(image)?;
    let working = if gray {
        ColorSpace::LinearRec2020.gray_profile()
    } else {
        ColorSpace::LinearRec2020.rgb_profile()
    };
    match output {
        OutputProfile::Space(ColorSpace::LinearRec2020) => {
            Ok((image.clone(), ColorSpace::LinearRec2020.icc(gray)))
        }
        OutputProfile::Space(space) => {
            let target = if gray {
                space.gray_profile()
            } else {
                space.rgb_profile()
            };
            Ok((convert(image, &working, &target)?, space.icc(gray)))
        }
        OutputProfile::Icc(bytes) => Ok((
            convert(image, &working, &icc_profile(bytes)?)?,
            bytes.clone(),
        )),
    }
}

/// CIE L*a*b* (D50) values of a working-space RGB image, for color
/// difference measurements.
///
/// # Errors
///
/// [`ColorError::Channels`] unless the image has 3 channels.
///
/// # Panics
///
/// Never: the Lab transform between built-in profiles always exists.
pub fn working_to_lab(image: &Image) -> Result<Vec<Lab>, ColorError> {
    if image.channels() != 3 {
        return Err(ColorError::Channels(image.channels()));
    }
    let lab = Profile::new_lab4_context(GlobalContext::new(), &D50).expect("Lab profile");
    let transform: Transform<[f32; 3], [f64; 3]> = Transform::new(
        &ColorSpace::LinearRec2020.rgb_profile(),
        PixelFormat::RGB_FLT,
        &lab,
        PixelFormat::Lab_DBL,
        Intent::RelativeColorimetric,
    )
    .expect("RGB to Lab transform");
    let input: Vec<[f32; 3]> = (0..image.pixel_count())
        .map(|i| [image.plane(0)[i], image.plane(1)[i], image.plane(2)[i]])
        .collect();
    let mut out = vec![[0.0; 3]; input.len()];
    transform.transform_pixels(&input, &mut out);
    Ok(out.into_iter().map(|[l, a, b]| Lab::new(l, a, b)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(values: &[[f32; 3]]) -> Image {
        let planes = (0..3)
            .map(|c| values.iter().map(|v| v[c]).collect())
            .collect();
        Image::from_planes(values.len(), 1, planes).unwrap()
    }

    fn pixel(image: &Image, i: usize) -> [f32; 3] {
        [image.plane(0)[i], image.plane(1)[i], image.plane(2)[i]]
    }

    #[allow(clippy::many_single_char_names)]
    /// An independent sRGB → L*a*b* (D50) conversion from the published
    /// formulas: IEC 61966-2-1, the sRGB primaries matrix, a Bradford
    /// adaptation to D50 and CIE 15 L*a*b*.
    fn reference_lab([r, g, b]: [f64; 3]) -> Lab {
        let linear = |v: f64| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (linear(r), linear(g), linear(b));
        let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
        let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175_0 * b;
        let z = 0.019_333_9 * r + 0.119_192_0 * g + 0.950_304_1 * b;
        let x50 = 1.047_811_2 * x + 0.022_886_6 * y - 0.050_127_0 * z;
        let y50 = 0.029_542_4 * x + 0.990_484_4 * y - 0.017_049_1 * z;
        let z50 = -0.009_234_5 * x + 0.015_043_6 * y + 0.752_131_6 * z;
        let f = |t: f64| {
            if t > 216.0 / 24_389.0 {
                t.cbrt()
            } else {
                (24_389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let (fx, fy, fz) = (f(x50 / 0.9642), f(y50), f(z50 / 0.8249));
        Lab::new(116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
    }

    #[test]
    fn known_srgb_patches_land_on_their_lab_values() {
        let patches = [
            [1.0, 1.0, 1.0],
            [0.5, 0.5, 0.5],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.8, 0.6, 0.2],
            [0.2, 0.4, 0.7],
            [0.03, 0.02, 0.01],
        ];
        #[allow(clippy::cast_possible_truncation)]
        let image = rgb(&patches.map(|p| p.map(|v: f64| v as f32)));
        let working = to_working(&image, &SourceProfile::AssumedSrgb).unwrap();
        let measured = working_to_lab(&working).unwrap();
        for (patch, lab) in patches.iter().zip(&measured) {
            let difference = delta_e_2000(*lab, reference_lab(*patch));
            assert!(
                difference < 0.5,
                "{patch:?}: ΔE00 {difference:.3} ({lab:?})"
            );
        }
        assert!((measured[0].l - 100.0).abs() < 0.01);
        assert!((measured[1].l - 53.389).abs() < 0.05);
    }

    #[test]
    fn every_output_space_round_trips() {
        // Colors inside every output gamut (power-law spaces clip negatives).
        let colors = [
            [0.18, 0.18, 0.18],
            [0.3, 0.2, 0.1],
            [0.1, 0.25, 0.15],
            [0.12, 0.1, 0.3],
            [0.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
        ];
        let image = rgb(&colors);
        for space in ColorSpace::ALL {
            let (output, icc) = from_working(&image, &OutputProfile::Space(space)).unwrap();
            assert!(Profile::new_icc(&icc).is_ok(), "{space:?}");
            let back = to_working(&output, &SourceProfile::Icc(icc)).unwrap();
            for i in 0..colors.len() {
                let (a, b) = (pixel(&image, i), pixel(&back, i));
                for c in 0..3 {
                    assert!((a[c] - b[c]).abs() < 2e-3, "{space:?} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn source_profiles_and_embedded_icc() {
        let image = rgb(&[[0.5, 0.25, 0.75]]);
        let assumed = to_working(&image, &SourceProfile::AssumedSrgb).unwrap();
        let embedded = to_working(
            &image,
            &SourceProfile::from_icc(Some(&ColorSpace::Srgb.icc(false))),
        )
        .unwrap();
        for c in 0..3 {
            assert!((pixel(&assumed, 0)[c] - pixel(&embedded, 0)[c]).abs() < 1e-4);
        }
        assert_eq!(SourceProfile::from_icc(None), SourceProfile::AssumedSrgb);
        assert_eq!(
            to_working(&image, &SourceProfile::LinearRec2020).unwrap(),
            image
        );
        assert_eq!(
            into_working(image.clone(), &SourceProfile::LinearRec2020).unwrap(),
            image
        );
        assert_eq!(
            into_working(image.clone(), &SourceProfile::AssumedSrgb).unwrap(),
            assumed
        );
        let (same, icc) =
            from_working(&image, &OutputProfile::Space(ColorSpace::LinearRec2020)).unwrap();
        assert_eq!(same, image);
        assert_ne!(icc, Vec::<u8>::new());
        let srgb_icc = ColorSpace::Srgb.icc(false);
        let (custom, embedded_icc) =
            from_working(&assumed, &OutputProfile::Icc(srgb_icc.clone())).unwrap();
        assert_eq!(embedded_icc, srgb_icc);
        assert!((pixel(&custom, 0)[0] - 0.5).abs() < 1e-3);
    }

    #[test]
    fn linear_values_beyond_white_survive() {
        let bright = rgb(&[[1.5, 1.2, 0.0]]);
        let (srgb, icc) = from_working(&bright, &OutputProfile::Space(ColorSpace::Srgb)).unwrap();
        assert!(pixel(&srgb, 0)[0] > 1.0);
        let back = to_working(&srgb, &SourceProfile::Icc(icc)).unwrap();
        assert!(
            (pixel(&back, 0)[0] - 1.5).abs() < 0.01,
            "{:?}",
            pixel(&back, 0)
        );
    }

    #[test]
    fn gray_images_stay_gray() {
        let gray = Image::from_planes(2, 1, vec![vec![0.5, 1.0]]).unwrap();
        let working = to_working(&gray, &SourceProfile::AssumedSrgb).unwrap();
        assert_eq!(working.channels(), 1);
        assert!(
            (working.plane(0)[0] - 0.214).abs() < 0.01,
            "{}",
            working.plane(0)[0]
        );
        let (output, icc) =
            from_working(&working, &OutputProfile::Space(ColorSpace::Srgb)).unwrap();
        assert!((output.plane(0)[0] - 0.5).abs() < 1e-3);
        assert!(Profile::new_icc(&icc).is_ok());
    }

    #[test]
    fn reports_bad_profiles_and_channels() {
        let image = rgb(&[[0.5, 0.5, 0.5]]);
        let bad = SourceProfile::Icc(b"not a profile".to_vec());
        assert!(matches!(
            to_working(&image, &bad),
            Err(ColorError::Profile(_))
        ));
        assert!(from_working(&image, &OutputProfile::Icc(b"junk".to_vec())).is_err());
        // An RGB profile cannot describe a gray image.
        let gray = Image::new(1, 1, 1).unwrap();
        let rgb_icc = SourceProfile::Icc(ColorSpace::Srgb.icc(false));
        assert!(matches!(
            to_working(&gray, &rgb_icc),
            Err(ColorError::Profile(_))
        ));
        let two = Image::new(1, 1, 2).unwrap();
        assert_eq!(
            to_working(&two, &SourceProfile::AssumedSrgb),
            Err(ColorError::Channels(2))
        );
        assert_eq!(
            into_working(two.clone(), &SourceProfile::LinearRec2020),
            Err(ColorError::Channels(2))
        );
        assert!(from_working(&two, &OutputProfile::Space(ColorSpace::Srgb)).is_err());
        assert_eq!(working_to_lab(&gray), Err(ColorError::Channels(1)));
        assert_eq!(
            ColorError::Channels(2).to_string(),
            "2 channels cannot be color managed (expected 1 or 3)"
        );
        assert!(
            ColorError::Profile("x".into())
                .to_string()
                .contains("unusable color profile")
        );
    }

    #[test]
    fn ids() {
        for space in ColorSpace::ALL {
            assert_eq!(ColorSpace::from_id(space.id()), Some(space));
        }
        assert_eq!(ColorSpace::from_id("cmyk"), None);
    }
}
