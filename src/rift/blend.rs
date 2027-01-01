//! Take just the start or the held sound from another preset. The halves
//! own disjoint controls. Auditioning ten attacks gives exactly the same
//! result as picking the tenth one directly.
use super::{Patch, preset};
use crate::Result;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Attack,
    Hold,
}

impl Patch {
    pub fn borrow_part(self, other: Self, part: Part) -> Self {
        let (start, hold) = match part {
            Part::Attack => (other, self),
            Part::Hold => (self, other),
        };
        let mut path = hold.path;
        path[..2].copy_from_slice(&start.path[..2]);
        // An implicit hold follows its original attack. Make that choice
        // explicit when importing an attack of another family.
        let end = hold.end();
        let colours = [
            start.imprint.map_or([0; 32], |v| v[0]),
            hold.imprint.map_or([0; 32], |v| v[1]),
        ];
        let ringing = [
            start.ringing.map_or([[0; 3]; 4], |v| v[0]),
            hold.ringing.map_or([[0; 3]; 4], |v| v[1]),
        ];
        let ringing = (ringing != [[[0; 3]; 4]; 2]).then_some(ringing);
        Self {
            family: start.family,
            ringing,
            imprint: (ringing.is_some() || colours != [[0; 32]; 2]).then_some(colours),
            arrival: (start.family != end || hold.arrival.is_some()).then_some(end),
            path,
            punch: start.punch,
            charge: start.charge,
            ..hold
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Borrow {
    /// Rift only. Copy the first two landmarks, initial material, Charge and Punch
    /// with attack, or the remaining landmarks and controls with hold.
    part: Part,
    /// Source factory scene, 1..100, applied before stroke, set or direction.
    #[schemars(range(min = 1, max = 100))]
    preset: u16,
}
impl Borrow {
    pub fn apply(&self, to: Patch) -> Result<Patch> {
        Ok(to.borrow_part(preset(self.preset)?.patch, self.part))
    }
}

pub(crate) fn reply(args: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        patch: Patch,
        other: Patch,
        part: Part,
    }
    let Request { patch, other, part } =
        serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
    patch.check()?;
    other.check()?;
    Ok(json!(patch.borrow_part(other, part)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swapping_a_half_keeps_the_other_half_independent() {
        let a = preset(73).unwrap().patch;
        let b = preset(65).unwrap().patch;
        let c = preset(1).unwrap().patch;
        let x = a.borrow_part(b, Part::Hold);
        assert_eq!(x, b.borrow_part(a, Part::Attack));
        assert_eq!(x, a.borrow_part(c, Part::Hold).borrow_part(b, Part::Hold));
        assert_eq!(
            x,
            b.borrow_part(c, Part::Attack).borrow_part(a, Part::Attack)
        );
        assert_eq!(x.punch, a.punch);
        assert_eq!(x.bloom, b.bloom);
        assert_eq!(x.space, b.space);
        assert_eq!(x.motion, b.motion);
        assert_eq!(x.family, a.family);
        assert_eq!(x.end(), b.end());
        assert_eq!(&x.path[..2], &a.path[..2]);
        assert_eq!(&x.path[2..], &b.path[2..]);
        assert_eq!(a.borrow_part(c, Part::Hold).end(), c.end());
        for v in crate::rift::catalog() {
            assert_eq!(v.patch.borrow_part(v.patch, Part::Hold), v.patch);
            assert_eq!(v.patch.borrow_part(v.patch, Part::Attack), v.patch);
        }
    }
}
