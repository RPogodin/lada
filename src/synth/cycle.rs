//! Render one period of the live loop after its space and delayed taps have
//! settled. The captured period has no leading or trailing transport fades.
use super::{Cache, Loader, Project, Region, Render, Result};

impl Region {
    pub fn cycle(p: &Project) -> Self {
        Self {
            from: p.loop_start,
            to: Some(p.loop_end),
            track: None,
            looping: true,
        }
    }
}

impl Render {
    /// The fraction returned is the preparation part of this render pass.
    /// The caller maps subsequent write or measurement progress onto the rest.
    pub(crate) fn for_export(
        p: &Project,
        region: Region,
        cache: &mut Cache,
        load: &Loader,
        progress: &mut dyn FnMut(f32) -> Result<()>,
    ) -> Result<(Self, f32)> {
        if !region.looping {
            return Ok((Self::new(p, region, cache, load)?, 0.));
        }
        let mut r = {
            let mut looped = p.clone();
            looped.loop_on = true;
            looped.loop_start = region.from;
            looped.loop_end = region.to.unwrap_or_else(|| p.length());
            Self::new(&looped, region, cache, load)?
        };
        let period = r.stop - r.start;
        // A 0.31 feedback delay followed by a 0.68 feedback room. Leave
        // enough full repeats for the residual to fall below one PCM24 bit.
        let mut history = 2 * super::CROSSFADE as u64;
        if p.echo > 0. {
            history += (r.space.delays[0].buf.len() as u64 + 8) * 18;
        }
        if p.space > 0. {
            history += (r.space.room[3].buf.len() as u64 + 8) * 52;
        }
        let warm = history.div_ceil(period) * period;
        let total = (warm + period) as f32;
        for start in (0..warm).step_by(4096) {
            progress(start as f32 / total)?;
            for _ in start..(start + 4096).min(warm) {
                r.frame();
            }
        }
        debug_assert_eq!(r.cursor, r.stop);
        r.wrap_or_release();
        r.loop_at = None;
        r.tail = 0;
        let ready = warm as f32 / total;
        progress(ready)?;
        Ok((r, ready))
    }
}
