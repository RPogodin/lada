//! A few five-note choices for starting a line by ear. Templates are targets,
//! never extra pitches. Play and save only rows that actually exist on the grid.
use crate::{Result, temperament::Grid};
use serde::Serialize;

mod approach;
mod bass;
mod focus;
mod neighbor;
mod next;
mod phrase;
mod repeat;
pub(crate) use neighbor::supports_neighbors;
pub use phrase::{Selection, Variation};
pub use repeat::Repeat;

#[derive(Debug, Serialize)]
pub struct Choice {
    pub id: &'static str,
    /// Scale degrees relative to the selected root, as used by Settings.
    pub steps: [i32; 5],
    /// Signed rows under Z X C V B N, including the repeated root.
    pub keys: [i32; 6],
    /// Actual intervals from the root, including the rotation of an unequal grid.
    pub cents: [f64; 5],
}

#[derive(Debug, Serialize)]
pub struct FiveNotes {
    pub tonic: i32,
    pub choices: Vec<Choice>,
}

pub(crate) fn root_step(tonic: i32, rows: i32) -> i32 {
    if tonic > rows / 2 {
        tonic - rows
    } else {
        tonic
    }
}

/// Only show the comparison if some root permits a step within the
/// movement limit. Equal divisions are invariant under rotation.
pub(crate) fn supports_variations(grid: Grid) -> bool {
    let roots = if grid.temperament.is_some() {
        grid.rows
    } else {
        1
    };
    (0..roots).any(|s| phrase::possible(grid, s))
}

/// Find the closest ascending five rows for each target without repeating
/// the same set. A 5-row grid has exactly one choice. Smaller grids need no
/// simplification, so keep them available through the normal scale picker.
pub fn choices(grid: Grid, tonic: i32) -> Result<FiveNotes> {
    let mut set = templates(grid, tonic)?;
    let mut unique = std::collections::BTreeSet::new();
    set.choices.retain(|c| unique.insert(c.steps));
    Ok(set)
}

// Two templates that coincide above one bass note can diverge above
// the next one in an unequal temperament. Keep their IDs until the
// complete phrase, then deduplicate the resulting edits.
fn templates(grid: Grid, tonic: i32) -> Result<FiveNotes> {
    if !(0..grid.rows).contains(&tonic) {
        return Err("Проверьте лад и тонику".into());
    }
    let mut choices: Vec<Choice> = Vec::new();
    if grid.rows >= 5 {
        let ratio = |r: f64| 1200. * r.log2();
        let root = grid.cents(tonic);
        for (id, targets) in [
            ("minor", [0., 300., 500., 700., 1000.]),
            ("lift", [0., 350., 500., 700., 1000.]),
            (
                "low",
                [
                    0.,
                    ratio(7. / 6.),
                    ratio(4. / 3.),
                    ratio(3. / 2.),
                    ratio(7. / 4.),
                ],
            ),
        ] {
            // Choose relative offsets in EDO to avoid a different rounding
            // tie after transposition. Unequal tunings need the physical root.
            let mut steps = [0; 5];
            for i in 1..5 {
                let nearest = if grid.temperament.is_some() {
                    grid.nearest(root + targets[i]) - tonic
                } else {
                    grid.nearest(targets[i])
                };
                // Reserve a row for each of the remaining degrees on small grids.
                steps[i] = nearest.clamp(steps[i - 1] + 1, grid.rows - (5 - i as i32));
            }
            let base = root_step(tonic, grid.rows);
            choices.push(Choice {
                id,
                steps,
                keys: std::array::from_fn(|i| base + steps.get(i).copied().unwrap_or(grid.rows)),
                cents: steps.map(|s| grid.cents(tonic + s) - root),
            });
        }
    }
    Ok(FiveNotes { tonic, choices })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temperament::Temperament::*;

    fn check(grid: Grid, tonic: i32) {
        let result = choices(grid, tonic).unwrap();
        assert_eq!(result.tonic, tonic);
        assert_eq!(result.choices.is_empty(), grid.rows < 5);
        for (i, c) in result.choices.iter().enumerate() {
            assert!(
                result.choices[..i]
                    .iter()
                    .all(|other| other.steps != c.steps)
            );
            assert_eq!(c.steps[0], 0);
            let base = root_step(tonic, grid.rows);
            assert_eq!(c.keys[..5], c.steps.map(|s| base + s));
            assert_eq!(c.keys[5], base + grid.rows);
            assert_eq!(c.cents[0], 0.);
            assert!(c.steps.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(c.cents.windows(2).all(|pair| pair[0] < pair[1]));
            assert!(c.steps[4] < grid.rows && c.cents[4] < 1200.);
            for (s, cents) in c.steps.into_iter().zip(c.cents) {
                let base = tonic - grid.rows;
                let actual = grid.cents(base + s) - grid.cents(base);
                assert!((actual - cents).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn no_dead_end_for_grids_coarser_than_a_semitone() {
        assert!(choices(Grid::from(9), 0).unwrap().choices.len() > 1);
        for edo in 2..12 {
            assert!(!supports_variations(Grid::from(edo)));
        }
        for edo in [12, 19, 24, 31, 53, 159, 600] {
            assert!(supports_variations(Grid::from(edo)));
        }
    }

    #[test]
    fn every_grid_and_every_root() {
        for edo in 2..=600 {
            let grid = Grid::from(edo);
            let at_zero = choices(grid, 0).unwrap();
            for tonic in 0..edo {
                check(grid, tonic);
                let here = choices(grid, tonic).unwrap();
                assert_eq!(at_zero.choices.len(), here.choices.len());
                for (a, b) in at_zero.choices.iter().zip(here.choices) {
                    assert_eq!(a.steps, b.steps);
                }
            }
        }
        for t in [Just, Pythagorean, Meantone, Slendro, Pelog] {
            for tonic in 0..t.rows() {
                check(Grid::new(t.rows(), Some(t)).unwrap(), tonic);
            }
        }
        assert!(choices(Grid::from(24), -1).is_err());
        assert!(choices(Grid::from(24), 24).is_err());
    }

    #[test]
    fn quarter_tones_are_audible_choices_not_rounded_to_midi() {
        let set = choices(Grid::from(24), 16).unwrap();
        assert_eq!(set.choices[0].steps, [0, 6, 10, 14, 20]);
        assert_eq!(set.choices[1].steps, [0, 7, 10, 14, 20]);
        assert_eq!(set.choices[1].cents[1], 350.);
        assert_eq!(set.choices[2].steps, [0, 5, 10, 14, 19]);
        assert_eq!(choices(Grid::from(5), 1).unwrap().choices.len(), 1);
        assert_eq!(choices(Grid::from(12), 1).unwrap().choices.len(), 2);
    }
}
