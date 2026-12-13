//! Methods and presets: good starting points per kind of subject.

use crate::depthmap::DepthMapOptions;
use crate::pyramid::PyramidOptions;
use crate::weighted::WeightedOptions;

/// A fusion method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// Per-pixel depth, interpolated between two frames: faithful colors and
    /// contrast on continuous surfaces.
    DepthMap,
    /// Laplacian pyramid: fine overlapping structures such as hairs.
    #[default]
    Pyramid,
    /// Smooth per-pixel weights: the most natural look on soft subjects.
    Weighted,
}

/// Kinds of subject with tuned settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Insects and other hairy subjects.
    Insects,
    /// Minerals, textures, flat or continuous surfaces.
    Minerals,
    /// Flowers and other soft subjects.
    Flowers,
    /// Products in the studio: large clean surfaces.
    Product,
}

/// Everything a fusion needs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Settings {
    /// The method used.
    pub method: Method,
    /// Options of the Depth Map method.
    pub depth_map: DepthMapOptions,
    /// Options of the Pyramid method.
    pub pyramid: PyramidOptions,
    /// Options of the Weighted method.
    pub weighted: WeightedOptions,
}

impl Preset {
    /// The settings of this preset.
    #[must_use]
    pub fn settings(self) -> Settings {
        let base = Settings::default();
        match self {
            Self::Insects => Settings {
                method: Method::Pyramid,
                ..base
            },
            Self::Minerals => Settings {
                method: Method::DepthMap,
                ..base
            },
            Self::Flowers => Settings {
                method: Method::Weighted,
                weighted: WeightedOptions {
                    smoothing: 3.0,
                    power: 3.0,
                    ..base.weighted
                },
                ..base
            },
            Self::Product => Settings {
                method: Method::DepthMap,
                depth_map: DepthMapOptions {
                    smoothing: 2.0,
                    radius: 4,
                    ..base.depth_map
                },
                ..base
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_choose_methods() {
        assert_eq!(Preset::Insects.settings().method, Method::Pyramid);
        assert_eq!(Preset::Minerals.settings().method, Method::DepthMap);
        assert_eq!(Preset::Flowers.settings().weighted.smoothing, 3.0);
        assert_eq!(Preset::Product.settings().depth_map.radius, 4);
        assert_eq!(Settings::default().method, Method::Pyramid);
    }
}
