//! An octave on the controller always spans twelve keys. Repeat keys between
//! scale degrees so that a stray black key still plays a pitch from the set.
use crate::temperament::Grid;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub(crate) struct Octave {
    /// MIDI 72..83, in project steps relative to A4. C (72) plays the tonic.
    pub steps: [i32; 12],
    pub rows_per_octave: i32,
    pub degrees: usize,
}

impl Octave {
    /// Validated project or tuning request. A missing scale means every row.
    pub fn new(grid: Grid, tonic: i32, scale: &[i32]) -> Self {
        let n = if scale.is_empty() {
            grid.rows as usize
        } else {
            scale.len()
        };
        let row = |i: usize| tonic + if scale.is_empty() { i as i32 } else { scale[i] };
        let steps = if n < 12 {
            // C E G for three, C D E G A for five, the white keys for seven.
            // Fixed shapes keep the same fingering across scales and roots.
            const ORDER: [usize; 12] = [0, 7, 4, 9, 2, 5, 11, 6, 10, 3, 1, 8];
            let mut i = 0;
            std::array::from_fn(|k| {
                if k > 0 && ORDER[..n].contains(&k) {
                    i += 1;
                }
                row(i)
            })
        } else if n == 12 {
            std::array::from_fn(row)
        } else if scale.is_empty() && grid.temperament.is_none() {
            // At least one row per semitone. Prefer the lower row on a tie.
            std::array::from_fn(|k| tonic + (k as i32 * grid.rows + 5) / 12)
        } else {
            // Fit strictly increasing degrees to the physical semitones.
            // Updating backwards keeps each row available at most once.
            // A greedy nearest-neighbour pass can strand a group of closely
            // spaced degrees at the end of the octave.
            let mut best = [(f64::INFINITY, [tonic; 12]); 12];
            best[0].0 = 0.;
            for i in 1..n {
                let r = row(i);
                let cents = grid.cents(r) - grid.cents(tonic);
                for k in (1..=11.min(i)).rev() {
                    let cost = best[k - 1].0 + (cents - k as f64 * 100.).powi(2);
                    if cost + 1e-8 < best[k].0 {
                        best[k] = (cost, best[k - 1].1);
                        best[k].1[k] = r;
                    }
                }
            }
            best[11].1
        };
        Self {
            steps,
            rows_per_octave: grid.rows,
            degrees: n,
        }
    }

    /// Extended for all 128 keys. The live players apply their own range limit.
    pub fn step(&self, key: u8) -> i32 {
        self.steps[usize::from(key % 12)] + (i32::from(key / 12) - 6) * self.rows_per_octave
    }

    /// Two stacked piano rows. S D and 2 3 play the first pair of black keys.
    pub(super) fn computer_keys(register: i32) -> Vec<Option<u8>> {
        const PAIR: [i32; 20] = [
            0, 2, 4, 5, 7, 9, 11, 12, 14, 16, -1, 1, 3, -1, 6, 8, 10, -1, 13, 15,
        ];
        let start = 72 + register * 12;
        (0..40)
            .map(|i| {
                let offset = PAIR[i % 20];
                let key = start + 12 * (i / 20) as i32 + offset;
                (offset >= 0 && key <= 127).then_some(key as u8)
            })
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::temperament::Temperament::*;

    fn check(grid: Grid, tonic: i32, scale: &[i32]) -> Octave {
        let map = Octave::new(grid, tonic, scale);
        assert_eq!(map.step(60), tonic - grid.rows);
        assert_eq!(map.step(72), tonic);
        for k in 0..=115 {
            assert_eq!(map.step(k + 12), map.step(k) + grid.rows);
        }
        let mut keys = vec![];
        for k in 0..12 {
            let r = map.step(72 + k);
            assert!(scale.is_empty() || scale.contains(&(r - tonic)));
            assert!((tonic..tonic + grid.rows).contains(&r));
            assert!(r <= map.step(73 + k));
            if r != map.step(71 + k) {
                keys.push(k);
            }
        }
        assert_eq!(keys.len(), map.degrees.min(12));
        if map.degrees == 5 {
            assert_eq!(keys, [0, 2, 4, 7, 9]);
        }
        if map.degrees == 7 {
            assert_eq!(keys, [0, 2, 4, 5, 7, 9, 11]);
        }
        map
    }

    #[test]
    fn repeat_shape_through_all_divisions_and_rotations_of_unequal_grids() {
        for rows in 2..=600 {
            let full = (0..rows).collect::<Vec<_>>();
            let grid = Grid::from(rows);
            assert_eq!(check(grid, rows - 1, &[]), check(grid, rows - 1, &full));
            check(grid, 0, &[0]);
        }
        for t in [Just, Pythagorean, Meantone, Slendro, Pelog] {
            let grid = Grid::new(t.rows(), Some(t)).unwrap();
            for tonic in 0..grid.rows {
                check(grid, tonic, &[]);
                for f in crate::five::choices(grid, tonic).unwrap().choices {
                    check(grid, tonic, &f.steps);
                }
            }
        }
    }

    #[test]
    fn adjacent_keys_can_share_a_degree_and_tonic_can_cross_the_octave() {
        let grid = Grid::from(24);
        let map = check(grid, 23, &[0, 7, 10, 14, 20]);
        assert_eq!(map.steps, [23, 23, 30, 30, 33, 33, 33, 37, 37, 43, 43, 43]);
        assert_eq!(map.step(64), 9);
        let diatonic = check(grid, 6, &[0, 4, 8, 10, 14, 18, 22]);
        assert_eq!(diatonic.step(71), 4);
        assert_eq!(diatonic.step(0), -138); // for export, below the live range
        assert_eq!(diatonic.step(127), 116);
    }

    #[test]
    fn dense_selected_scales_minimise_the_total_squared_interval_error() {
        // Compare with every way of removing two non-tonic degrees.
        let grid = Grid::from(53);
        let scale = [0, 1, 6, 7, 8, 9, 12, 21, 24, 30, 38, 39, 41, 50];
        let map = check(grid, 17, &scale);
        let cost = |steps: &[i32]| {
            steps
                .iter()
                .enumerate()
                .map(|(k, &s)| (grid.cents(s - 17) - k as f64 * 100.).powi(2))
                .sum::<f64>()
        };
        for i in 1..13 {
            for j in i + 1..14 {
                let set: Vec<i32> = scale
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| *k != i && *k != j)
                    .map(|(_, s)| s + 17)
                    .collect();
                assert!(cost(&map.steps) <= cost(&set) + 1e-8);
            }
        }
    }
}
