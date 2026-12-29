# Offline listening edition

This build produces one local HTML file with 21 editable Lada projects and 42 AAC recordings. Each pair compares the original tuning with the nearest pitches in 12 EDO. Timing, expression curves and arrangement stay aligned. A listener can download the score for the current piece.

## Build

Run on macOS after `scripts/package-mac.sh`. Lada renders the examples and the system `afconvert` encoder writes AAC. The generator normalizes both versions and checks their frame counts. The player compensates for remaining loudness differences.

```sh
python3 -I scripts/listening/build.py dist/Lada.app/Contents/MacOS/edo target/listen dist/Lada-listen.html
```

After a change limited to the reader, reuse the existing render files.

```sh
python3 -I scripts/listening/build.py --pack target/listen dist/Lada-listen.html
```

## Test

Install the [developer browser dependencies](../../docs/BUILD.md#verify-the-interface). The WebKit test mutes the output, blocks network requests and checks playback, A/B switching, cueing, score downloads and small-screen layout.

```sh
node scripts/listening/smoke.cjs dist/Lada-listen.html
```
