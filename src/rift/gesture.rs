//! Capture an improvised motion as a normal patch. Five time landmarks
//! and one duration travel with the sound. No performance log is retained.
use super::Patch;
use crate::Result;
use serde::Deserialize;
use serde_json::{Value, json};

impl Patch {
    /// Each point is [elapsed milliseconds, brightness, air]. Sample by
    /// time, so that a pause made with the pointer becomes part of the sound.
    /// A very short or long stroke keeps its proportions at the time limit.
    pub fn performed(mut self, stroke: &[[f32; 3]]) -> Result<Self> {
        if !(2..=1024).contains(&stroke.len())
            || stroke[0][0] != 0.
            || stroke.windows(2).any(|p| p[1][0] <= p[0][0])
            || stroke.iter().any(|[t, x, y]| {
                !(0.0..=30000.).contains(t)
                    || !(0.0..=100.).contains(x)
                    || !(0.0..=100.).contains(y)
            })
        {
            return Err("Проверьте время и координаты жеста Rift".into());
        }
        let duration = stroke[stroke.len() - 1][0];
        let mut next = 1;
        self.path = std::array::from_fn(|i| {
            let at = duration * (i as f32 * 0.25);
            while next + 1 < stroke.len() && stroke[next][0] < at {
                next += 1;
            }
            let [t0, x, y] = stroke[next - 1];
            let [t1, u, v] = stroke[next];
            if at == t1 {
                return [u, v];
            }
            let blend = (at - t0) / (t1 - t0);
            [x + (u - x) * blend, y + (v - y) * blend]
        });
        self.bloom = ((duration.max(65.) / 65.).log2() / 0.055).min(100.);
        self.check()?;
        Ok(self)
    }
}

pub(crate) fn reply(a: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Capture {
        patch: Patch,
        stroke: Vec<[f32; 3]>,
    }
    let take: Capture = serde_json::from_value(a.clone()).map_err(|e| e.to_string())?;
    take.patch.check()?;
    Ok(json!(take.patch.performed(&take.stroke)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_points_keep_their_time_and_capture_requires_a_valid_clock() {
        let p = Patch::default();
        let q = p
            .performed(&[[0., 20., 80.], [500., 20., 80.], [1000., 80., 0.]])
            .unwrap();
        assert_eq!(
            q.path,
            [[20., 80.], [20., 80.], [20., 80.], [50., 40.], [80., 0.]]
        );
        assert!((q.seconds() - 1.).abs() < 1e-5);
        assert_eq!(
            p,
            Patch {
                bloom: p.bloom,
                path: p.path,
                ..q
            }
        );
        for (t, b) in [(1., 0.), (30000., 100.)] {
            let s = p.performed(&[[0., 100., 1.], [t, 0., 81.]]).unwrap();
            assert_eq!(s.bloom, b);
            assert_eq!(s.path[2], [50., 41.]);
        }
        assert!(p.performed(&[]).is_err());
        assert!(p.performed(&[[0., 0., 0.]; 1025]).is_err());
        for v in [
            [0., 50., 50.],
            [1., -1., 50.],
            [1., 50., f32::NAN],
            [30001., 0., 100.],
        ] {
            assert!(p.performed(&[[0., 50., 50.], v]).is_err());
        }
    }
}
