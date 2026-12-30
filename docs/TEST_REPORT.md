# Lada verification guide

Run the [source checks](BUILD.md) and [VST3 host checks](../plugin/BUILD.md) before packaging. The following cases describe what the tests cover and how to interpret the results.

| Area | Check |
| --- | --- |
| Pitch | Every division from 2 to 600, negative steps, ratios, cent offsets and five unequal grids |
| Score | Undo, stale revisions, portable projects, sample round trips and independent plug-in state |
| Playback | Tempo changes, looping, voice limits, MIDI input, bends, pressure and CC74 |
| Editor | Window sizing, selection, transport, 50,000 notes in 600 EDO and concurrent MCP clients |
| Continuum | Both languages at 840 × 500, freehand and reverse drawing, Z locking, region erasing, cuts, pen pressure samples, exact values, per-axis zoom and reduced motion |
| Expression | Eight independent controls, sliced envelopes across notes, unison gain, a bass anchor and MIDI round trips in three formats |
| Wave library | Round-trip a patch with two 16-frame tables through a workspace and a portable file, check score isolation, case-insensitive Cyrillic search, recall, undo and MCP permissions |
| Wave keyboard | Check short taps in one audio block, eight voices, independent releases, Hold, scale mapping, simulated MIDI sustain, focus loss and a VST3 draft with the host stopped |
| Lada Wave | Render all 192 patches, check finite peaks and distinct output, compare pitch offsets on a custom partial and verify the pitch transient, LFO and stereo motion |
| Wave editor | Exercise five pages at 840 × 500, 1024 × 720 and 1366 × 840 in both languages. Test Shift, envelope handles, morph, stars, draft history and project undo |
| Wave MCP | Check both profiles with the SDK, branch two sounds, submit them and compare the stored render byte for byte with the 24 EDO chord audition |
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

The release test checks packaged projects against the editor, reopens the 23 score examples, inspects MIDI exports and verifies the example WAV measurements. FL Studio hardware and instrument results have [separate compatibility notes](ROLL-QA.md).
