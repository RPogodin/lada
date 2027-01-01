# Build Lada Roll, Rift and Wave

Start from the [desktop build setup](../docs/BUILD.md) with the PCM bank in place. Use macOS 13+, Apple Clang and a macOS SDK, CMake, Ninja, Bash, Python 3 and both Rust targets.

## Get the VST3 SDK

The release uses the MIT-licensed [Steinberg SDK v3.8.1 build 84](https://github.com/steinbergmedia/vst3sdk/tree/v3.8.1_build_84). Only four submodules are required. The checkout stays outside Git’s tracked files.

```sh
git clone --branch v3.8.1_build_84 --depth 1 https://github.com/steinbergmedia/vst3sdk.git .research/vst3sdk
git -C .research/vst3sdk submodule update --init --depth 1 base cmake pluginterfaces public.sdk
source scripts/env.sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
scripts/build-roll.sh
```

Set `VST3_SDK` to an absolute path for an existing SDK. The result is `target/roll/Lada Roll.vst3`. For local iteration, `NATIVE_ONLY=1` builds the host architecture. Changes to Rust, embedded HTML, JavaScript, the guide or screenshots require rebuilding the Rust library.

## Test and package Lada Roll

```sh
scripts/test-roll-host.sh headless
LADA_LANG=en LADA_ROLL_VISIBLE=1 scripts/test-roll-host.sh ui
scripts/test-roll-host.sh dls
scripts/test-roll-host.sh track-wave
scripts/test-roll-host.sh track-dls
python3 plugin/tests/pitch.py shift-dls
scripts/test-roll-host.sh meter-dls
python3 plugin/tests/pitch.py meter-tone meter-dls
REUSE_ROLL=1 scripts/package-roll.sh
```

The headless test checks two independent component states, transport, test audio and outgoing MIDI. The UI test drives the actual WKWebView and records the roll, tuning dialog and routing controls under `target/roll-test`. The DLS test uses the system instrument. Optional `omni` and `omni-vst` modes require your own installed Omnisphere AU and VST3. Keep third-party states local.

The `meter-dls` mode presses **Test** on the control tone, checks the MIDI-only message and reads the two pitches returned by the hosted instrument. Use `LADA_LANG=ru` or `LADA_LANG=en` to check a particular translation. The optional `meter-omni` and `meter-omni-vst` modes run the same check on locally installed instruments. The host writes test screenshots and a separate audio file for each channel into `target/roll-test`. The plug-in itself keeps test audio in memory only.

The package script runs Steinberg’s validator, checks both CPU slices and the signature, then creates the FL Studio generator preset and the test-tone project from Lada’s own state. The resulting archive is `dist/LadaRoll-macOS.zip`. The [musician’s guide](../docs/FL-STUDIO.md) covers installation and routing.

The dedicated slot checks start on MIDI output, assign a track instrument, change all three FX scopes, check that its MIDI stays local and reload the saved state. To test an installed copy of Omnisphere, use `track-omni-vst` or `track-omni`. The latter selects Audio Unit. Run `scripts/test-roll-host.sh track-duet` to play Omnisphere VST3 on the left and Apple DLS on the right, verify their onset times after restoring the session, then duplicate the DLS track.

## Build Wave and Rift as instruments

Use the same SDK and Rust targets as Lada Roll. The two plug-ins are separate instruments with distinct class IDs. They need no sample bank or installed copy of Lada. The optional testing of nested instruments below requires the Lada Roll build and the desktop bank.

```sh
source scripts/env.sh
scripts/build-instruments.sh
scripts/test-instruments.sh headless
LADA_LANG=en scripts/test-instruments.sh ui
LADA_LANG=ru scripts/test-instruments.sh ui
node scripts/qa-vst-mcp.mjs
REUSE_INSTRUMENTS=1 scripts/package-instruments.sh
```

The products live in `target/instruments`. Set `NATIVE_ONLY=1` for development on one architecture. Packaging expects both CPU slices, ad hoc signatures, a self-contained instrument page and a signed `Contents/Helpers/lada-vst-mcp` in each bundle. The archive `dist/Lada-Instruments-macOS.zip` includes a short guide to [installing and playing the instruments](../docs/INSTRUMENTS.md) in English and Russian. Set `LADA_DIST_DIR` to use a different output directory.

The host instantiates the public plug-in classes. The headless run exercises both buffer formats, event offsets, MIDI mapping, note expression, host automation, pitch and state. The UI run needs a graphical session. It opens both editors, drives the controls and closes them. The MCP run uses the [JavaScript SDK](../docs/BUILD.md#verify-the-interface) with an actual packaged stdio helper, enables two independent links, compares two offline renders and tests review and disconnection.

During packaging, `plugin/tests/check_starter.py` reads the three generated FL Studio projects. It compares the notes with the exported MIDI, extracts the VST3 states and calls `scripts/test-instruments.sh starter`. The test host renders both parts twice and the script checks the samples before writing the duet WAV. This runs independently of FL Studio.

To check the built-in choices and both VST3s as nested instruments, build Lada Roll first. The Python check uses a temporary home for the test hosts and copies of the bundles. Add `--app dist/Lada.app` to include standalone Lada. These tests leave the normal plug-in folders alone.

The Roll host starts with a built-in patch, connects the matching VST3 and checks that the sound and project tuning arrive together. It edits the plug-in, cancels and then confirms a transfer back to the built-in editor. After another unsaved edit it checks that undo and reconnection recover the live state, and redo returns to the same built-in sound. The track interface requires a matching instrument class and an explicit handshake. Other plug-in states stay opaque.

```sh
scripts/test-roll-host.sh track-rift
scripts/test-roll-host.sh track-wave
python3 -I scripts/test-hosted-instruments.py --lang en
```

## Components

- `src/desktop/plugin.rs` manages one isolated score per plug-in instance.
- `src/desktop/plugin/engine.rs` plans pitch bends, expressive events and channel allocation outside the audio callback.
- `plugin/Synth.mm` adapts MIDI, Note Expression, state, host parameters and the editor to the instrument class selected at build time. `src/device/` implements the common instrument engine and the optional per-window link.
- `scripts/instrument-ui.py` assembles the shared editor sources, including the keyboard, Rift drawing surface and Wave panels. Rebuild the instrument bundles after any interface change.
- `plugin/Roll.mm` implements the Lada Roll VST3 class. `Instrument.hpp` hosts AU and `VSTInstrument.mm` hosts VST3 instruments.
- `ui/` is shared with the app. `plugin/roll.js` and `plugin/roll.css` add the synth and routing strip.
- The bundle includes `Steinberg-MIT.txt`, the project license, Rust notices and acoustic sample credits.
