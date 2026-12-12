//! Tiled processing: images are cut into tiles with an apron (an overlap
//! for filters and pyramids), so peak memory depends on the tile size, not on
//! the image size or the number of frames.

use crate::image::{Image, Rect};

/// One tile: the `core` it is responsible for and the `outer` rectangle
/// (core plus apron) it reads. `outer` may reach beyond the image; reading it
/// with [`Image::region`] repeats the edge pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// Pixels this tile produces.
    pub core: Rect,
    /// Pixels this tile reads.
    pub outer: Rect,
    /// Apron width in pixels.
    pub apron: usize,
}

/// Cuts a `width × height` image into tiles of at most `size × size` pixels
/// with an `apron` of extra pixels on every side, row by row.
///
/// # Panics
///
/// If `size` is zero.
#[must_use]
pub fn tiles(width: usize, height: usize, size: usize, apron: usize) -> Vec<Tile> {
    assert!(size > 0, "tile size must be positive");
    let mut result = Vec::new();
    for y in (0..height).step_by(size) {
        for x in (0..width).step_by(size) {
            let core = Rect::new(
                x.cast_signed(),
                y.cast_signed(),
                size.min(width - x),
                size.min(height - y),
            );
            let outer = Rect::new(
                core.x - apron.cast_signed(),
                core.y - apron.cast_signed(),
                core.width + 2 * apron,
                core.height + 2 * apron,
            );
            result.push(Tile { core, outer, apron });
        }
    }
    result
}

/// Applies `process` tile by tile. `process` receives the tile's outer region
/// and must return an image of the same size and channel count as `output`
/// expects; only its core part is kept.
///
/// # Panics
///
/// If `process` returns an image of the wrong size, or `size` is zero.
pub fn apply_tiled(
    input: &Image,
    output_channels: usize,
    size: usize,
    apron: usize,
    mut process: impl FnMut(&Image) -> Image,
) -> Image {
    let mut output = Image::new(input.width(), input.height(), output_channels)
        .expect("the input image is not empty");
    for tile in tiles(input.width(), input.height(), size, apron) {
        let result = process(&input.region(tile.outer));
        assert!(
            result.width() == tile.outer.width && result.height() == tile.outer.height,
            "a tile result must have the size of its input"
        );
        let core = Rect::new(
            apron.cast_signed(),
            apron.cast_signed(),
            tile.core.width,
            tile.core.height,
        );
        output.paste(
            &result,
            core,
            tile.core.x.cast_unsigned(),
            tile.core.y.cast_unsigned(),
        );
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_the_image_without_overlap() {
        let grid = tiles(10, 7, 4, 2);
        assert_eq!(grid.len(), 6);
        assert_eq!(grid[0].core, Rect::new(0, 0, 4, 4));
        assert_eq!(grid[0].outer, Rect::new(-2, -2, 8, 8));
        assert_eq!(grid[2].core, Rect::new(8, 0, 2, 4));
        assert_eq!(grid[5].core, Rect::new(8, 4, 2, 3));
        let area: usize = grid.iter().map(|t| t.core.width * t.core.height).sum();
        assert_eq!(area, 70);
    }

    #[test]
    #[should_panic(expected = "tile size must be positive")]
    fn zero_tile_size_panics() {
        let _ = tiles(4, 4, 0, 0);
    }

    #[test]
    fn tiled_processing_equals_whole_image_processing() {
        let data: Vec<f32> = (0..9 * 5).map(|v| (v * 7 % 13) as f32).collect();
        let input = Image::from_planes(9, 5, vec![data]).unwrap();
        // A 3 × 3 box blur with clamped edges needs an apron of 1.
        let blur = |image: &Image| {
            let mut out = Image::new(image.width(), image.height(), 1).unwrap();
            for y in 0..image.height() {
                for x in 0..image.width() {
                    let region =
                        image.region(Rect::new(x.cast_signed() - 1, y.cast_signed() - 1, 3, 3));
                    out.set(0, x, y, region.plane(0).iter().sum::<f32>() / 9.0);
                }
            }
            out
        };
        let whole = blur(&input);
        let tiled = apply_tiled(&input, 1, 4, 1, blur);
        assert_eq!(tiled, whole);
    }

    #[test]
    #[should_panic(expected = "a tile result must have the size of its input")]
    fn wrong_result_size_panics() {
        let input = Image::new(4, 4, 1).unwrap();
        let _ = apply_tiled(&input, 1, 2, 0, |_| Image::new(1, 1, 1).unwrap());
    }

    #[test]
    #[should_panic(expected = "a tile result must have the size of its input")]
    fn wrong_result_height_panics() {
        let input = Image::new(4, 4, 1).unwrap();
        let _ = apply_tiled(&input, 1, 2, 0, |_| Image::new(2, 1, 1).unwrap());
    }
}
