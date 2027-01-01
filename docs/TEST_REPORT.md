# Lada verification guide

Run the [source checks](BUILD.md) and [VST3 host checks](../plugin/BUILD.md) before packaging. The following cases describe what the tests cover and how to interpret the results.

| Area | Check |
| --- | --- |
| Pitch | Every division from 2 to 600, negative steps, ratios, cent offsets and five unequal grids |
| Score | Undo, stale revisions, portable projects, sample round trips and independent plug-in state |
| Playback | Tempo changes, looping, voice limits, MIDI input, bends, pressure and CC74 |
| Recording | Keyboard and MIDI attacks across the Record press, delayed input, count-in and the last note held while closing |
| Editor | Window sizing, selection, transport, 50,000 notes in 600 EDO and concurrent MCP clients |
| Workspace | Track previews, compact sidebar, overview pan and edge zoom, Escape, lane height and tuning comparisons without changing the score |
| Continuum | Both languages at 840 × 500, freehand and reverse drawing, Z locking, region erasing, cuts, pen pressure samples, exact values, per-axis zoom and reduced motion |
| Expression | Eight independent controls, sliced envelopes across notes, unison gain, a bass anchor and MIDI round trips in three formats |
| Rift bank | Render all 100 sounds, check finite output and distinct signals. Measure a fine pitch offset in 24 EDO. Check the six-part demo and portable sound settings |
| Rift editor | Draw a path, play and replay a timed gesture, borrow an attack or sustain, compare a fit with the original and test both WAV input methods. Drop sound files into either editor and check tuning, output, undo and rejection of mismatched instruments |
| Rift suggestions | Rank a short, low line and sustained chords, compare each result with the individual fit and check the same options through MCP |
| Rift MCP | Compare drafts in context and on one riff. Verify borrowing, gesture timing, recording profiles, ringing intervals, review-only access and direct application |
| VST3 instruments | Test both sample formats, independent bends, unequal tunings, sustain and expression. Check helper discovery, host automation, preview isolation and state recall |
| VST3 MCP | Share two real editor windows. Offer two variations from the helper, keep one by hand, dismiss the other and verify that closing the window revokes access |
| Wave library | Round-trip a patch with two 16-frame tables through a workspace and a portable file, check score isolation, case-insensitive Cyrillic search, recall, undo and MCP permissions |
| Wave keyboard | Check short taps in one audio block, eight voices, independent releases, Hold, scale mapping, simulated MIDI sustain, focus loss and a VST3 draft with the host stopped |
| Wave intervals | Compare a bent voice against a fixed reference across a glide, test each unequal tuning, check VST3 at 44.1, 48 and 96 kHz and compare MCP frequencies with both modes |
| Wave gestures | Sweep 120 values on two pressed keys. Measure the held oscillator after a 20 dB gain reduction, a grid retune and a 50-cent wheel movement. Exercise simulated channel pressure and CC74 and suspend audio before releasing |
| Lada Wave | Render all 208 patches, check finite peaks and distinct output, compare pitch offsets on a custom partial and verify the pitch transient, LFO and stereo motion |
| Wave editor | Exercise six pages at 840 × 500, 1024 × 720 and 1366 × 840 in both languages. Test Shift, envelope handles, simultaneous cutoff and resonance, morph, pinned intervals, stars, independent draft histories and project undo |
| Wave MCP | Check both profiles with the SDK, branch two sounds, verify both parts of a single A/B WAV, submit them and compare the stored render byte for byte with the 24 EDO chord audition |
| Wave review | Audition a proposed patch on an empty second track, preserve feedback, save an edited copy and accept the submitted original. Exclude takes with tempo edits and reject stale IDs |
| Inserts | Boost and bypass on individual notes, the track and the master, note selection, undo, project recall, hard pan and a frequency response graph |
| Hosted instruments | Separate Wave, Apple DLS, Omnisphere AU and VST3 cases, live editors, stereo return, local MIDI ownership, state recall and 24-bit WAV bounce |
| Agent drafts | Execute the eleven MCP examples, inspect the clipped depth plot, listen to the draft and check the score revision |
| English | Patch and tuning names, dialog labels, guide search and preservation of user text |
| MCP | Direct and review-only schemas, dry runs, proposal acceptance, media responses and stale drafts |
| Offline files | Guide navigation, images, search, A/B audio alignment and downloadable project data |
| Packaging | Signatures, architecture slices, checksums and clean archive extraction |

## Release smoke test

Run this after the full app packaging script. The offline listening edition requires the system AAC encoder on macOS. See [the listening build](../scripts/listening/README.md) for the browser checks.

```sh
python3 -I scripts/listening/build.py dist/Lada.app/Contents/MacOS/edo target/listen dist/Lada-listen.html
python3 -I scripts/release-smoke.py
```

The release test checks packaged projects against the editor, reopens the 24 score examples, inspects MIDI exports and verifies the example WAV measurements. FL Studio hardware and instrument results have [separate compatibility notes](ROLL-QA.md).
