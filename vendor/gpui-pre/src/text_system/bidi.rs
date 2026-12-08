// PHOENIX PATCH (bidi, docs/gpui-patches.md): shared helpers for right-to-left runs and
// visual hit testing. Platform shapers hand runs over in visual order (x ascending), and the
// glyph indices of a right-to-left run then go down. These helpers keep the caret, hit
// testing and selection boxes right on such lines.

use crate::{LineLayout, Pixels, px};
use smallvec::SmallVec;

/// Left edge of every glyph of a shaped run, from `(advance, offset)` pairs in the order the
/// shaper returned the glyphs.
///
/// A left-to-right run starts at `origin_x` and moves right. A right-to-left run (odd bidi
/// level, as DirectWrite reports it) starts at its right edge `origin_x` and moves left, with
/// glyphs and advances still in logical order; a positive `offset` moves a glyph along the
/// reading direction.
pub fn glyph_run_positions(
    origin_x: f32,
    right_to_left: bool,
    glyphs: impl IntoIterator<Item = (f32, f32)>,
) -> impl Iterator<Item = f32> {
    glyphs
        .into_iter()
        .scan(origin_x, move |pen, (advance, offset)| {
            if right_to_left {
                *pen -= advance;
                Some(*pen - offset)
            } else {
                let x = *pen + offset;
                *pen += advance;
                Some(x)
            }
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VisualCluster {
    pub left: Pixels,
    pub right: Pixels,
    pub start: usize,
    pub end: usize,
    pub right_to_left: bool,
    pub run_ix: usize,
}

impl VisualCluster {
    fn leading_x(&self) -> Pixels {
        if self.right_to_left { self.right } else { self.left }
    }

    fn trailing_x(&self) -> Pixels {
        if self.right_to_left { self.left } else { self.right }
    }
}

impl LineLayout {
    /// Whether glyph indices and x positions both grow along the runs, i.e. the line has no
    /// right-to-left run. Hit testing takes the plain left-to-right path then. Shapers may
    /// store a right-to-left run in visual order (indices going down) or in logical order
    /// (x going down); either one takes the bidi path.
    pub fn is_logically_ordered(&self) -> bool {
        let mut last_index = 0;
        let mut last_x = f32::MIN;
        for run in &self.runs {
            for glyph in &run.glyphs {
                if glyph.index < last_index || glyph.position.x.0 < last_x {
                    return false;
                }
                last_index = glyph.index;
                last_x = glyph.position.x.0;
            }
        }
        true
    }

    pub(crate) fn visual_clusters(&self) -> SmallVec<[VisualCluster; 32]> {
        let mut glyphs: SmallVec<[(Pixels, usize, usize); 64]> = self
            .runs
            .iter()
            .enumerate()
            .flat_map(|(run_ix, run)| {
                run.glyphs
                    .iter()
                    .map(move |glyph| (glyph.position.x, glyph.index, run_ix))
            })
            .collect();
        if !glyphs.is_sorted_by(|a, b| a.0 <= b.0) {
            glyphs.sort_by(|a, b| a.0.cmp(&b.0));
        }

        let mut clusters: SmallVec<[VisualCluster; 32]> = SmallVec::new();
        for (x, index, run_ix) in glyphs {
            if let Some(last) = clusters.last_mut()
                && last.start == index
            {
                continue;
            }
            if let Some(last) = clusters.last_mut() {
                last.right = x.max(last.left);
            }
            clusters.push(VisualCluster {
                left: x,
                right: x,
                start: index,
                end: index,
                right_to_left: false,
                run_ix,
            });
        }
        if let Some(last) = clusters.last_mut() {
            last.right = self.width.max(last.left);
        }

        let mut starts: SmallVec<[usize; 32]> = clusters.iter().map(|c| c.start).collect();
        starts.sort_unstable();
        starts.dedup();
        for cluster in &mut clusters {
            let next = starts.partition_point(|&s| s <= cluster.start);
            cluster.end = starts.get(next).copied().unwrap_or(self.len).max(cluster.start);
        }
        let count = clusters.len();
        for ix in 0..count {
            let VisualCluster { start, end, .. } = clusters[ix];
            let precedes_next = ix + 1 < count && clusters[ix + 1].end == start;
            let follows_previous = ix > 0 && clusters[ix - 1].start == end && end > start;
            clusters[ix].right_to_left = precedes_next || follows_previous;
        }
        clusters
    }

    pub(crate) fn bidi_x_for_index(&self, index: usize) -> Pixels {
        let clusters = self.visual_clusters();
        if index >= self.len {
            return clusters
                .iter()
                .max_by_key(|c| c.start)
                .map_or(self.width, VisualCluster::trailing_x);
        }
        clusters
            .iter()
            .filter(|c| c.start <= index)
            .max_by_key(|c| c.start)
            .or_else(|| clusters.iter().min_by_key(|c| c.start))
            .map_or(px(0.), VisualCluster::leading_x)
    }

    pub(crate) fn bidi_index_for_x(&self, x: Pixels) -> Option<usize> {
        if x >= self.width {
            return None;
        }
        let clusters = self.visual_clusters();
        let hit = clusters
            .iter()
            .rev()
            .find(|c| c.left <= x)
            .or(clusters.first());
        Some(hit.map_or(0, |c| c.start))
    }

    pub(crate) fn bidi_closest_index_for_x(&self, x: Pixels) -> usize {
        let clusters = self.visual_clusters();
        let end_x = clusters
            .iter()
            .max_by_key(|c| c.start)
            .map_or(self.width, VisualCluster::trailing_x);
        clusters
            .iter()
            .map(|c| (c.leading_x(), c.start))
            .chain([(end_x, self.len)])
            .fold((Pixels::MAX, self.len), |best, (edge, ix)| {
                let distance = (edge - x).abs();
                if distance < best.0 { (distance, ix) } else { best }
            })
            .1
    }

    pub(crate) fn bidi_font_run_for_index(&self, index: usize) -> Option<usize> {
        self.visual_clusters()
            .iter()
            .filter(|c| c.start <= index)
            .max_by_key(|c| c.start)
            .map(|c| c.run_ix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontId, GlyphId, ShapedGlyph, ShapedRun, point};

    fn layout(runs: &[&[(f32, usize)]], width: f32, len: usize) -> LineLayout {
        LineLayout {
            font_size: px(16.),
            width: px(width),
            ascent: px(12.),
            descent: px(4.),
            runs: runs
                .iter()
                .enumerate()
                .map(|(font, glyphs)| ShapedRun {
                    font_id: FontId(font),
                    glyphs: glyphs
                        .iter()
                        .map(|&(x, index)| ShapedGlyph {
                            id: GlyphId(1),
                            position: point(px(x), px(0.)),
                            index,
                            is_emoji: false,
                        })
                        .collect(),
                })
                .collect(),
            len,
        }
    }

    fn arabic() -> LineLayout {
        let text = "\u{0633}\u{0644}\u{0627}\u{0645}";
        assert_eq!(text.len(), 8);
        layout(&[&[(0., 6), (10., 4), (20., 2), (30., 0)]], 40., 8)
    }

    fn mixed() -> LineLayout {
        let text = "ab \u{0633}\u{0644} cd";
        assert_eq!(text.len(), 10);
        layout(
            &[
                &[(0., 0), (10., 1), (20., 2)],
                &[(30., 5), (40., 3)],
                &[(50., 7), (60., 8), (70., 9)],
            ],
            80.,
            10,
        )
    }

    #[test]
    fn left_to_right_runs_keep_the_advance_order() {
        let xs: Vec<f32> = glyph_run_positions(5., false, [(10., 0.), (0., -3.), (7., 1.)]).collect();
        assert_eq!(xs, vec![5., 12., 16.]);
    }

    #[test]
    fn right_to_left_runs_start_at_their_right_edge() {
        let xs: Vec<f32> = glyph_run_positions(30., true, [(10., 0.), (8., 0.), (12., 0.)]).collect();
        assert_eq!(xs, vec![20., 12., 0.]);
        let marks: Vec<f32> = glyph_run_positions(30., true, [(10., 0.), (0., 2.)]).collect();
        assert_eq!(marks, vec![20., 18.]);
    }

    #[test]
    fn ordering_detects_right_to_left_glyphs() {
        assert!(layout(&[&[(0., 0), (10., 1)], &[(20., 2)]], 30., 3).is_logically_ordered());
        assert!(!arabic().is_logically_ordered());
        assert!(!mixed().is_logically_ordered());
    }

    #[test]
    fn caret_of_a_right_to_left_word_moves_left() {
        let line = arabic();
        let xs: Vec<f32> = [0, 2, 4, 6, 8]
            .into_iter()
            .map(|ix| f32::from(line.x_for_index(ix)))
            .collect();
        assert_eq!(xs, vec![40., 30., 20., 10., 0.]);
    }

    #[test]
    fn hit_testing_a_right_to_left_word() {
        let line = arabic();
        assert_eq!(line.index_for_x(px(35.)), Some(0));
        assert_eq!(line.index_for_x(px(5.)), Some(6));
        assert_eq!(line.index_for_x(px(40.)), None);
        assert_eq!(line.closest_index_for_x(px(38.)), 0);
        assert_eq!(line.closest_index_for_x(px(2.)), 8);
        assert_eq!(line.closest_index_for_x(px(21.)), 4);
    }

    #[test]
    fn mixed_line_keeps_each_run_direction() {
        let line = mixed();
        assert_eq!(f32::from(line.x_for_index(0)), 0.);
        assert_eq!(f32::from(line.x_for_index(2)), 20.);
        assert_eq!(f32::from(line.x_for_index(3)), 50.);
        assert_eq!(f32::from(line.x_for_index(5)), 40.);
        assert_eq!(f32::from(line.x_for_index(7)), 50.);
        assert_eq!(f32::from(line.x_for_index(10)), 80.);
        assert_eq!(line.index_for_x(px(45.)), Some(3));
        assert_eq!(line.index_for_x(px(33.)), Some(5));
        assert_eq!(line.closest_index_for_x(px(29.)), 2);
        assert_eq!(line.closest_index_for_x(px(52.)), 3);
        assert_eq!(line.font_id_for_index(4), Some(FontId(1)));
        assert_eq!(line.font_id_for_index(8), Some(FontId(2)));
    }

    #[test]
    fn right_to_left_paragraph_with_latin_on_the_left() {
        let text = "\u{0633}\u{0644} ab";
        assert_eq!(text.len(), 7);
        let line = layout(&[&[(0., 5), (10., 6)], &[(20., 4), (30., 2), (40., 0)]], 50., 7);
        assert_eq!(f32::from(line.x_for_index(0)), 50.);
        assert_eq!(f32::from(line.x_for_index(5)), 0.);
        assert_eq!(f32::from(line.x_for_index(6)), 10.);
        assert_eq!(line.index_for_x(px(12.)), Some(6));
        assert_eq!(line.closest_index_for_x(px(49.)), 0);
    }

    #[test]
    fn right_to_left_run_stored_in_logical_order() {
        let line = layout(&[&[(30., 0), (20., 2), (10., 4), (0., 6)]], 40., 8);
        assert!(!line.is_logically_ordered());
        assert_eq!(f32::from(line.x_for_index(0)), 40.);
        assert_eq!(f32::from(line.x_for_index(4)), 20.);
        assert_eq!(f32::from(line.x_for_index(8)), 0.);
        assert_eq!(line.index_for_x(px(35.)), Some(0));
        assert_eq!(line.closest_index_for_x(px(1.)), 8);
    }

    #[test]
    fn ligature_clusters_share_one_box() {
        let line = layout(&[&[(0., 4), (0., 4), (12., 0)]], 24., 6);
        let clusters = line.visual_clusters();
        assert_eq!(clusters.len(), 2);
        assert_eq!((clusters[0].start, clusters[0].end), (4, 6));
        assert_eq!((clusters[1].start, clusters[1].end), (0, 4));
        assert_eq!(f32::from(line.x_for_index(4)), 12.);
        assert_eq!(f32::from(line.x_for_index(5)), 12.);
    }

    #[test]
    #[ignore = "timing probe"]
    fn hit_testing_cost() {
        use std::{hint::black_box, time::Instant};
        let ltr: Vec<(f32, usize)> = (0..200).map(|i| (i as f32 * 7., i)).collect();
        let line = layout(&[&ltr], 1400., 200);
        let rtl: Vec<(f32, usize)> = (0..200).map(|i| (i as f32 * 7., 398 - 2 * i)).collect();
        let rtl_line = layout(&[&rtl], 1400., 400);
        let old_x_for_index = |line: &LineLayout, index: usize| {
            for run in &line.runs {
                for glyph in &run.glyphs {
                    if glyph.index >= index {
                        return glyph.position.x;
                    }
                }
            }
            line.width
        };
        let rounds = 2_000;
        let time = |f: &dyn Fn(usize) -> Pixels| {
            let started = Instant::now();
            for _ in 0..rounds {
                for index in (0..200).step_by(5) {
                    black_box(f(black_box(index)));
                }
            }
            started.elapsed().as_nanos() as f64 / (rounds * 40) as f64
        };
        let (mut old, mut new, mut bidi) = (f64::MAX, f64::MAX, f64::MAX);
        for _ in 0..7 {
            old = old.min(time(&|ix| old_x_for_index(&line, ix)));
            new = new.min(time(&|ix| line.x_for_index(ix)));
            bidi = bidi.min(time(&|ix| rtl_line.x_for_index(ix * 2)));
        }
        eprintln!("x_for_index on a 200-glyph line: upstream {old:.1} ns, patched LTR {new:.1} ns, RTL {bidi:.1} ns");
    }
}
