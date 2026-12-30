//! Predict the first channel conflict while the editor prepares a score.
//! Only the compatibility predicate also runs on the real-time thread.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    Bend,
    Gesture,
    Key,
    Channels,
    Capacity,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Warning {
    pub at: u32,
    pub bar: u32,
    pub beat: u32,
    pub reason: Reason,
    pub suggestion: Option<Routing>,
    pub count: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Pitch {
    pub key: u8,
    pub wheel: u16,
    pub moving: bool,
}

impl Pitch {
    pub fn conflict(self, other: Self) -> Option<Reason> {
        if self.moving || other.moving {
            Some(Reason::Gesture)
        } else if self.wheel != other.wheel {
            Some(Reason::Bend)
        } else if self.key == other.key {
            Some(Reason::Key)
        } else {
            None
        }
    }
}

struct Held {
    end: u32,
    track: usize,
    pitch: Pitch,
}

pub(super) fn check(plan: &Plan) -> Option<Warning> {
    let o = plan.options;
    if plan.missing != 0 {
        return None;
    }
    let p = &plan.p;
    let (from, to) = plan.excerpt.unwrap_or((0, p.length()));
    let mut held = Vec::<Held>::with_capacity(VOICE_LIMIT);
    let mut first = None;
    let mut track_safe = true;
    let mut tracks = 0;
    let mut peak = 0;
    for h in plan
        .hits
        .iter()
        .take_while(|h| h.begin < to)
        .filter(|h| h.end > from)
    {
        if p.tracks[h.track].wave.is_some() || p.tracks[h.track].external.is_some() {
            continue;
        }
        let at = h.begin.max(from);
        held.retain(|v| v.end > at);
        if held.len() >= VOICE_LIMIT {
            first.get_or_insert((at, Reason::Capacity));
            track_safe = false;
            peak = VOICE_LIMIT + 1;
            break;
        }
        let note = &p.tracks[h.track].notes[h.note];
        let pitch = Pitch {
            key: h.key,
            moving: !note.bend.is_empty() || note.modulation.has_controls(),
            wheel: wheel(h.pitch + note.bend_at_tick(at) / 100., h.key, o.bend),
        };
        tracks = tracks.max(h.track + 1);
        peak = peak.max(held.len() + 1);
        if o.routing == Routing::Voices {
            if held.len() >= o.channels as usize {
                first.get_or_insert((at, Reason::Channels));
            }
        } else {
            for other in &held {
                if let Some(reason) = pitch.conflict(other.pitch) {
                    let same_track = other.track == h.track;
                    track_safe &= !same_track;
                    if same_track || o.routing == Routing::Single {
                        first.get_or_insert((at, reason));
                    }
                }
            }
        }
        held.push(Held {
            end: h.end,
            track: h.track,
            pitch,
        });
    }
    let (at, reason) = first?;
    let available = 17 - o.first as usize;
    // Keep multi-timbral parts on fixed channels when possible. A voice
    // assignment uses one independent channel per simultaneous note.
    let (suggestion, count) = if o.routing == Routing::Single && track_safe && tracks <= available {
        (Some(Routing::Tracks), tracks)
    } else if peak <= available {
        (Some(Routing::Voices), peak)
    } else {
        (None, peak)
    };
    Some(Warning {
        at,
        bar: at / PPQ / p.beats_per_bar + 1,
        beat: at / PPQ % p.beats_per_bar + 1,
        reason,
        suggestion,
        count,
    })
}
