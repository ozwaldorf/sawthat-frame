//! One bit per pixel scan conversion of glyph outlines, with dropout control.

use alloc::vec::Vec;
use core::ops::Range;
use libm::{ceilf, floorf, sqrtf};
use skrifa::PathSink;

/// Longest a curve is split into
const MAX_SEGMENTS: f32 = 16.0;

/// A glyph outline flattened to line segments, in pixels with y up from the baseline
#[derive(Default)]
pub struct Outline {
    /// Segments as (x0, y0, x1, y1)
    lines: Vec<[f32; 4]>,
    start: (f32, f32),
    pen: (f32, f32),
}

impl Outline {
    /// Number of segments for a curve whose control points span `reach` pixels
    fn segments(reach: f32) -> usize {
        ceilf(sqrtf(reach) * 2.0).clamp(1.0, MAX_SEGMENTS) as usize
    }

    /// Call `set` with the column and row of each pixel inside the outline: those whose center
    /// it covers and, with `dropout`, one for each part too thin to cover any. Row 0 is the row
    /// above the baseline. Only pixels within `clip` (columns, rows) are visited, which bounds
    /// the work for an outline of any extent.
    pub fn fill(
        &self,
        dropout: bool,
        clip: (Range<i32>, Range<i32>),
        mut set: impl FnMut(i32, i32),
    ) {
        let mut crossings = Vec::new();
        // Rows fill the outline; columns only restore what the rows dropped
        for columns in [false, true] {
            if columns && !dropout {
                break;
            }
            // (along, across) per end: across is the axis the scan lines are spaced on
            let ends = |line: &[f32; 4]| match columns {
                false => ((line[0], line[1]), (line[2], line[3])),
                true => ((line[1], line[0]), (line[3], line[2])),
            };
            let (within, scans) = match columns {
                false => (&clip.0, &clip.1),
                true => (&clip.1, &clip.0),
            };
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for line in &self.lines {
                let ((_, a), (_, b)) = ends(line);
                low = low.min(a.min(b));
                high = high.max(a.max(b));
            }
            if low >= high {
                return;
            }
            for scan in (floorf(low) as i32).max(scans.start)..(ceilf(high) as i32).min(scans.end) {
                let center = scan as f32 + 0.5;
                crossings.clear();
                for line in &self.lines {
                    let ((x0, y0), (x1, y1)) = ends(line);
                    if (y0 <= center) != (y1 <= center) {
                        let at = x0 + (center - y0) * (x1 - x0) / (y1 - y0);
                        crossings.push((at, if y1 > y0 { 1i32 } else { -1 }));
                    }
                }
                crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let (mut winding, mut from) = (0, 0.0);
                for &(at, turn) in &crossings {
                    if winding == 0 {
                        from = at;
                    }
                    winding += turn;
                    if winding != 0 {
                        continue;
                    }
                    // Pixels whose centers are in from..at
                    let (first, end) = (ceilf(from - 0.5) as i32, ceilf(at - 0.5) as i32);
                    let mut put = |along: i32| match columns {
                        false => set(along, scan),
                        true => set(scan, along),
                    };
                    if first >= end {
                        let middle = floorf((from + at) / 2.0) as i32;
                        if dropout && within.contains(&middle) {
                            put(middle);
                        }
                    } else if !columns {
                        (first.max(within.start)..end.min(within.end)).for_each(put);
                    }
                }
            }
        }
    }
}

impl PathSink for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        (self.start, self.pen) = ((x, y), (x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.lines.push([self.pen.0, self.pen.1, x, y]);
        self.pen = (x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (px, py) = self.pen;
        let n = Self::segments((px - cx).abs() + (py - cy).abs() + (cx - x).abs() + (cy - y).abs());
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
            self.line_to(a * px + b * cx + c * x, a * py + b * cy + c * y);
        }
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (px, py) = self.pen;
        let n = Self::segments(
            (px - ax).abs()
                + (py - ay).abs()
                + (ax - bx).abs()
                + (ay - by).abs()
                + (bx - x).abs()
                + (by - y).abs(),
        );
        for i in 1..=n {
            let (t, u) = (i as f32 / n as f32, 1.0 - i as f32 / n as f32);
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line_to(
                a * px + b * ax + c * bx + d * x,
                a * py + b * ay + c * by + d * y,
            );
        }
    }

    fn close(&mut self) {
        if self.pen != self.start {
            self.line_to(self.start.0, self.start.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Outline {
        let mut outline = Outline::default();
        outline.move_to(x0, y0);
        outline.line_to(x1, y0);
        outline.line_to(x1, y1);
        outline.line_to(x0, y1);
        outline.close();
        outline
    }

    fn pixels(outline: &Outline, dropout: bool) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        outline.fill(dropout, (-8..8, -8..8), |x, y| out.push((x, y)));
        out.sort_unstable();
        out.dedup();
        out
    }

    #[test]
    fn fills_covered_centers() {
        let out = pixels(&rect(0.0, 0.0, 2.0, 1.0), false);
        assert_eq!(out, vec![(0, 0), (1, 0)]);
        assert_eq!(pixels(&rect(0.6, 0.0, 1.4, 2.0), false), vec![]);
    }

    #[test]
    fn visits_only_the_clip() {
        let far = 3.0e7;
        let out = pixels(&rect(-far, -far, far, far), true);
        assert_eq!(out.len(), 16 * 16);
        assert_eq!((out[0], out[255]), ((-8, -8), (7, 7)));
        assert_eq!(pixels(&rect(20.6, 0.0, 21.4, 2.0), true), vec![]);
    }

    #[test]
    fn dropout_restores_thin_stems() {
        // Too thin to cover a center on either axis
        assert_eq!(
            pixels(&rect(0.6, 0.0, 1.4, 2.0), true),
            vec![(1, 0), (1, 1)]
        );
        assert_eq!(
            pixels(&rect(0.0, 0.6, 2.0, 1.4), true),
            vec![(0, 1), (1, 1)]
        );
    }
}
