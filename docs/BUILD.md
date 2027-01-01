# Build Lada from source

Run commands from the repository root. The desktop app and VST3 target **macOS 13 or later**. Install Xcode Command Line Tools, Git, Rust 1.89 or newer with Cargo, and Python 3 for the packaging and test scripts. The editor uses system AppKit, WebKit, AudioToolbox and CoreMIDI. No Node installation or web server is required to run it.

## Get the source and samples

Git contains the source, lockfile, recording manifest, docs and test suite. The 24 acoustic instruments use a separate pinned PCM file from the release. Both downloads for musicians include that file already.

```sh
git clone https://github.com/RPogodin/lada.git
cd lada
source scripts/env.sh
scripts/get-acoustic.sh
cargo fetch --locked
cargo build --locked
```

The sample script checks `assets/acoustic/SHA256SUMS` and leaves an existing bank in place. If the release is unavailable, use the [rebuild procedure](ACOUSTIC.md#credits-and-reproducibility). For a binary built outside the usual Cargo target tree, set `LADA_ACOUSTIC` to the directory containing `bank.pcm`. Packaged apps and plug-ins use their own resources.

## Start a development session

Use a fresh workspace for experiments so the editor and MCP client share a disposable score. These commands create a session, print the tool schemas and open the GUI.

```sh
session=$(mktemp -d)
target/debug/edo tools --review-only
target/debug/edo --workspace "$session" gui
```

The executable is named `edo`. Run `edo --help` for the command list. A client starts `edo --workspace DIR mcp --review-only`. For the focused Wave server use `edo --workspace DIR mcp --wave --review-only`. The local packaging script also writes `dist/lada-wave-review.mcp.json` and `dist/lada-wave.mcp.json` with paths to that build. Copy the configuration from the app after moving it. For repeatable language checks, set `LADA_LANG=en` or `LADA_LANG=ru` before launching a process. Remove this override to test the saved preference.

## Verify the engine

Use the locked dependency versions. The plug-in feature enables the Rust scheduler and instance-state tests without requiring an installed DAW. Some tests exercise local communication and temporary audio files.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features plugin -- -D warnings
cargo test --locked --features plugin -- --include-ignored
python3 -I scripts/docs-smoke.py target/debug/edo
```

The documentation test executes the call sequence in the [MCP worked example](MCP.md#worked-example) in a temporary directory. The source bank and SDK do not belong in a commit.

## Verify the interface

Optional developer tests use Node, Playwright with its WebKit browser, and the MCP JavaScript SDK v1. Install them outside the source tree. The following commands assume a recent Node installation with npm and npx.

```sh
deps=$(mktemp -d)
npm install --prefix "$deps" playwright @modelcontextprotocol/sdk@1
"$deps/node_modules/.bin/playwright" install webkit
export LADA_PW="$deps/node_modules/playwright"
export MCP_SDK="$deps/node_modules/@modelcontextprotocol/sdk/dist/esm"
node scripts/mcp-smoke.mjs
LADA_LANG=ru node scripts/ui-smoke.cjs
LADA_GUIDE=1 LADA_PICTURES=1 node scripts/english-smoke.cjs
```

The English check writes real editor screenshots under `output/playwright/en` when pictures are enabled. The Russian test includes the large-score and multi-client checks. Both drive an isolated Rust process over local pipes.

## Check external tuning formats

The optional compatibility test reads real exports using two independent MIT libraries. Put the three headers from [Surge Tuning Library](https://github.com/surge-synthesizer/tuning-library/tree/fce2d895f1a9c7a5d1a447db25a6eb1a9a3a62ed/include) in `.research/surge-tuning`. Place [AnaMark Tuning Library](https://github.com/zardini123/AnaMark-Tuning-Library/tree/9d6160141f53235807ac65381ab3839a35ab4856) in `.research/ana-check`. Both are development tools. Neither ships with the app.

```sh
clang++ -std=c++20 -O1 -I.research/surge-tuning scripts/scala-check.cpp -o target/scala-check
clang++ -std=c++17 -I.research/ana-check scripts/tun-check.cpp \
  .research/ana-check/TUN_Scale.cpp .research/ana-check/TUN_StringTools.cpp -o target/tun-check
python3 -I scripts/scala-smoke.py target/debug/edo target/scala-check target/tun-check
```

The script checks mapped pitches against 31 projects and all 128 keys of four C to C keyboards. The writer follows the integer and exact tables in [sections 3.5 and 3.6 of the AnaMark specification](https://www.mark-henning.de/files/am/Tuning_File_V2_Doc.pdf). A file check cannot predict how a particular synth handles its own tuning, transposition or pitch modulation.

## Package the Universal app

Install both Rust targets on a Mac. The script compiles each architecture and combines them with `lipo`. It uses an ad hoc signature and performs local signature checks. The build does not use a Developer ID or submit to Apple.

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
scripts/package-mac.sh
codesign --verify --strict dist/Lada.app
node scripts/guide-smoke.cjs dist/Lada-guide.html
```

Use `LADA_ONLY_APP=1 scripts/package-mac.sh` to skip rendering examples. `LADA_LANG=ru target/debug/edo guide > Lada-guide-ru.html` writes the Russian help as a self-contained file. For the VST3 wrapper, SDK and plug-in host tests see [Build Lada Roll](../plugin/BUILD.md).

### Include per-track VST3 and AU hosting

Set `VST3_SDK` to the complete [SDK checkout](../plugin/BUILD.md) and put CMake on PATH before packaging. The app builds, signs and embeds the Universal `LadaTracks.dylib` helper in its Frameworks directory. A bare Cargo binary or a development app built without the SDK still supports Rift, Wave and FX. Use the official app archive for the full instrument selector.

```sh
python3 scripts/qa-track-mac.py dist/Lada.app dls
```

This optional GUI check opens Apple DLS in a disposable score, stores a patch and verifies a stereo PCM24 bounce. Use `vst` or `au` in place of `dls` to test an installed, licensed copy of Omnisphere. Add `--lang ru` for the Russian interface.

## Package Rift and Wave

Follow the [instrument build](../plugin/BUILD.md#build-wave-and-rift-as-instruments) for the two VST3s. The signed helper in either bundle implements `edo mcp --vst` without an app installation. The app also supports `edo --workspace DIR mcp --rift --review-only`. All focused profiles have [MCP examples](MCP.md#rift-mcp).

The following command makes a new archive with the original 24 EDO score, full mix, six portable sounds and the same riff rendered on each instrument. It asks Rift MCP for the timing, renders with the desktop engine and checks the exported sound files against the score.

```sh
python3 -I scripts/package-rift.py dist/Lada.app/Contents/MacOS/edo dist/Lada-Rift.zip
```

## Assemble a release from a commit

The release command reads **Git HEAD** and builds in a temporary directory. Uncommitted files stay out of the packages. Set up the [VST3 SDK](../plugin/BUILD.md) and acoustic bank first. For a new release, update the package version in `Cargo.toml`, refresh `Cargo.lock`, increment the app build number in `native/Info.plist` and commit a dated entry in [CHANGELOG.md](../CHANGELOG.md). The bundle scripts read the product version from Cargo.

```sh
source scripts/env.sh
python3 -I scripts/package-release.py
```

Look under `dist/releases/vX.Y.Z/` for the Universal app and plug-in archives, editable examples, listening edition, offline guides, changelog, source commit and SHA-256 checksums. The command checks the signatures, exercises the VST3 validator and test host, runs the release checks and verifies the archives before moving them into place. It leaves existing releases alone. Run `shasum -a 256 -c SHA256SUMS.txt` inside the version directory to verify a copy. Publication is a separate step.

## Keep both rolls in sync

Every current and future score feature must be available in the step roll and Continuum Roll. Keep a single Rust score and shared commands. A projection change must preserve IDs, pitches, envelopes, selection, transport, revision and undo. Retain all seven sound curves when a command changes only time or pitch. Explicitly document any external instrument limits.

Check both views in standalone Lada and Lada Roll VST3, in English and Russian. Exercise keyboard entry as well as dragging, a compact window and reduced motion. Provide an equivalent operation for MCP clients using score coordinates. A client must be able to inspect, preview and propose the result without operating a GUI. Check the two views against the same saved score and include at least one regression test for each new behavior.

## Source layout

| Directory | Responsibility |
| --- | --- |
| `src/` | Rust score, tuning, synthesis, audio, project history, export and MCP |
| `src/desktop/` | Editor commands, plug-in state and scheduling |
| `native/` | AppKit window, menus, MIDI and system integrations |
| `ui/` | Shared WebKit piano roll, dialogs, offline reader and English catalog |
| `plugin/` | VST3 entry point, AU and VST3 hosting, integration tests |
| `assets/` | Timbre data and reproducible acoustic catalog |
| `tests/` and `scripts/` | Integration tests, reproducible builds and packaging |

The [project license](../LICENSE) covers Lada. Consult [dependency notices](NOTICE.txt) and the [sample credits](ACOUSTIC.md#credits-and-reproducibility) when redistributing a build.
