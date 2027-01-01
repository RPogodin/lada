# Changelog

Changes for musicians, plug-in hosts and agent clients are grouped by release following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Lada uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.17.0] - 2027-01-02

### Added

- **[Lada Rift](docs/INSTRUMENTS.md#lada-rift)** turns a drawing into the life of a note. Choose one of 100 sounds, draw a path or play it in time. Move four controls for punch, bloom, motion and space. Pressure and brightness can move each held voice independently.
- **For this part** suggests eight fitted sounds for selected notes or a recent MIDI phrase. **Before fit** restores the original preset. Use `for_track` in `rift_search` or `for_draft` in `vst_search` to get the same suggestions through MCP.
- **My notes** in both VST3 editors lets you play a phrase once and hear different sounds on it. The preview keeps your timing, touch and bends in memory for this instance.
- **Charge** brings out higher harmonics as you play faster. Choose **Burst** to compare it on one key with identical velocity. A pause resets the sound.
- **Similar sounds** finds alternatives to a preset or your own drawing. Search by attack or sustain, borrow just that part and return to your original in one click. **Sound from WAV** takes the colour of a recording and saves a small synthesis profile with the patch.
- **[Lada Rift and Lada Wave VST3](docs/INSTRUMENTS.md#install-the-vst3-instruments)** work as separate instruments in a Mac DAW. Both include English and Russian editors, keyboard tuning, per-channel pitch bend, note expression and automatable sound controls. Shift the keyboard by whole octaves or individual scale steps. The Start folder includes three FL Studio projects and two MIDI files. Transfer sounds with `.ladasynth` files.
- **[Rift MCP](docs/MCP.md#rift-mcp)** lets an agent offer sounds for a specific track. The **[VST3 MCP](docs/MCP.md#vst3-mcp)** helper lets a musician share a single plug-in window and compare two proposals while the arrangement plays. Sharing is off by default.
- **Radio Shadow** is an editable 24 EDO example with six Rift parts. The listening pack includes the project, a stereo mix, ten playable sounds, the same riff on each and two versions of Burst to compare Charge.
- **Objects** adds four sounds based on keys, a cable, glass and a latch. Drop a WAV to try your own recording. Drop a `.ladasynth` file to bring in a sound and keep the track’s tuning and output level.

### Changed

- Press **⇧I** in Lada or Lada Roll to choose Rift, Wave, the built-in library or an installed instrument from one list. Double-click to open the editor. Click the sound name on the track to return.
- Switch between the built-in and VST3 versions of the same instrument on a Lada track without exporting a preset. The built-in editor previews the plug-in’s current sound before replacing it.
- Undoing a switch from either live Lada VST3 restores the sound you last heard, including changes made since the last track preset save.
- When loaded as a VST3 on a Lada track, Rift and Wave take incoming pitch from that track. You can shift the preview keyboard without transposing the arrangement.
- Both synth editors can play the same riff or chord progression in the active tuning. Rift can also adjust its four controls to fit the spacing and register of a part. Compare the result against the original before keeping it.

### Compatibility

- New projects that use Rift require Lada 1.17 or later. Existing Lada Wave tracks keep their sounds. The new VST3 instruments have their own plug-in IDs and can be installed alongside Lada Roll.
- Mac bundles include Intel and Apple Silicon binaries. They are signed ad hoc and have no Apple notarization. See the [host test notes](docs/ROLL-QA.md#rift-and-wave-in-117) for the FL Studio 20 shutdown issue observed during testing.

## [1.16.0] - 2027-01-01

### Added

- **[Track previews](docs/EDITOR.md#edit-the-piano-roll)** show the rhythm, pitch contour and bends of each part. Press **⌘B** in Lada or Lada Roll to collapse the track list and keep the previews in view.
- **Overview** lets you drag the visible window to pan or pull either edge to zoom. Double-click it or press **⇧⌘0** to see the whole timeline. Drag the divider above velocity or automation to resize that lane. Piano and Continuum remember their own heights while the editor is open.
- **Analyze** ranks tunings by how far they would move the notes on the selected track. Click a row to compare by ear in the app or open tuning settings in the plug-in.
- Read frequency and gain at an EQ point, inspect the position and pitch of a bend, and see peak and loudness values along a measured mix. Lada Wave shows envelope and filter values as you drag.

### Changed

- The toolbar puts Piano and Continuum side by side. The pencil previews the snapped note before you draw. Hover over a note to see which edge you can trim.
- Updated the time ruler, velocity handles, automation curves and Continuum depth view. The instrument browser now shows sound counts for each family.

### Fixed

- A computer keyboard or MIDI note played immediately after pressing **Record** could be missed if its timestamp preceded the audio engine’s reply. Recording now accepts those attacks and still excludes events from before the take and during count-in.
- Kept tuning and transport controls within the compact 840 × 500 plug-in window in English and Russian.

## [1.15.0] - 2026-12-31

### Added

- **[Interval](docs/EDITOR.md#tune-oscillator-b)** lets you tune Wave oscillator B by ear, in cents or with a ratio such as `13:8`. Switch between a fixed interval and the nearest interval in the project tuning. Read both frequencies and the difference in cents. Pin the target to try it on other factory sounds.
- The **Intervals** family adds 16 presets, bringing the bank to 208. Try **Twin Pines** for a fifth that follows the project grid or **Half Moon** for a fixed 7:4.
- **[Compare](docs/EDITOR.md#compare-two-sounds)** keeps two editable sounds with independent undo histories. Press **2** to copy the first sound, then use **1** and **2** to switch. **Apply** uses the active version. Save a copy of the other to keep both.
- Drag the new filter graph horizontally for cutoff and vertically for resonance. One undo restores both controls. The standalone Wave keyboard also responds to pitch bend, channel pressure and brightness (CC74).
- **[Wave MCP](docs/MCP.md#compare-wave-intervals)** accepts `set.ratio` in `wave_patch`. Use `compare_to` in `wave_audition` for one WAV with both sounds and separate pitch and level measurements.
- **[Play a proposal in Wave](docs/EDITOR.md#play-an-agents-sound)** before accepting it. Single-track sound proposals get a compact comparison view with oscillator previews, number shortcuts and single-note playback on empty tracks. You can save an edited copy and return to the original proposal with your feedback intact.

### Changed

- With **Auto play** on, 17 continuous controls now glide while you physically hold a key. The attack and oscillator phase continue through changes. **Hold** still retriggers a latched chord at the end of an edit so you can compare short sounds.
- Existing projects retain fixed oscillator tuning. Preset numbers 1–192 are unchanged. Use Lada and Lada Roll 1.15 or later for patches with grid tracking enabled.

## [1.14.0] - 2026-12-31

### Added

- **[Save a Wave sound](docs/EDITOR.md#save-and-reuse-a-sound)** without changing the track. Add search tags, archive older versions and restore them from **My sounds**. Open a copy, then use **⌘Z** to return to the previous draft. The standalone app shares these copies with **My Instruments**.
- **Export .lada** carries a single patch, its imported wavetables and the source tuning. Open a file in Wave to take a sound from another project without importing its notes. Lada Roll also has a private **Session** tab for temporary copies.
- [Wave MCP](docs/MCP.md#work-with-my-sounds) can search saved patches with `wave_search` and use `saved_id` in `wave_patch`. Direct mode adds `wave_save` for approved copies. The proposals-only profile can audition library sounds and cannot write to the library.

### Changed

- The direct Wave profile is now labeled **Wave · Apply and save**. Existing `mcp --wave` commands keep working. Saving creates a new entry and leaves the score revision intact.

## [1.13.0] - 2026-12-31

### Added

- **[Play a Wave draft](docs/EDITOR.md#play-a-draft)** with up to eight notes at once. Hold the on-screen keys, drag across them or play **Z–/** and **Q–P**. **Shift** gives a softer attack. The standalone app also accepts velocity and sustain from a connected MIDI keyboard.
- Turn on **Hold** with **H** and build a chord one note at a time. With **Auto play** enabled, compare presets and hear a new attack after each edit. Press **Esc** to release all keys.
- Use **Scale** or **S** to try only the pitches in the current scale. The project keeps its original notes.

### Changed

- Wave now follows the length of your key presses. Even a click shorter than an audio block has an audible attack. The plug-in monitors draft keys locally while the host is stopped, without duplicating notes at the MIDI output.

## [1.12.0] - 2026-12-31

### Added

- **[Wave MCP](docs/MCP.md#wave-mcp)** lets an agent try a sound on an isolated note or a chord in the project tuning. Ask for two patches on the same phrase and choose between them in Lada. Use `mcp --wave --review-only` for proposals, or `mcp --wave` to also allow applying a patch.
- Wave has its own 64-step undo history. Recover a modified patch after changing presets, importing a WAV or starting over with **Init**. The project still records a single change when you click **Apply**.
- Star factory sounds and filter the browser to favorites. Search by oscillator shape as well as by name, number or family.

### Changed

- **[Lada Wave](docs/EDITOR.md#lada-wave)** now shows both oscillator sweeps and the active waveforms. Drag directly across a display to morph it. Adjust ten voice knobs with vertical drags, hold **Shift** for smaller steps or type an exact value.
- Shape the amplitude envelope by moving its A, D, S and R handles. The keyboard shows pitch steps, frequency and distance from the nearest 12 EDO note. All five pages fit the 840 × 500 plug-in window in English and Russian.
- Existing MCP connections can use `instruments` with `source: "wave"`, `track`, `revision` and `set` to draft a few control changes while retaining the other settings and imported tables.

## [1.11.0] - 2026-12-31

### Added

- **[Lada Wave](docs/EDITOR.md#lada-wave)** brings a polyphonic synth to the standalone editor and Lada Roll. Browse 192 presets across eight families, play the keys in your tuning and compare a patch against the original phrase before applying it.
- Import your own WAV cycles or wavetables into either oscillator. Sweep through the frames with the morph slider or an LFO. Each patch saves up to 16 frames with 64 harmonics and their phase per frame.
- Morph between two shapes on each oscillator, draw harmonics, detune up to seven voices and shape a pitch attack. Draw a repeating LFO for the filter, morph, vibrato, tremolo or pan. Chorus, tempo echo and reverb travel with the patch.
- **[Track instruments](docs/EDITOR.md#track-instruments)** let you run different installed VST3 or Audio Unit synths in one project. Select a track, click **VST3 / AU**, find the instrument and choose **Connect & open**. Lada suggests a bend range and channel count for the notes on that track. Save the settings and plug-in patch with the score.
- **[FX](docs/EDITOR.md#effects)** adds independent processing for selected notes, a track and the stereo master. Drag the EQ points or type exact frequencies and gains. Adjust the low cut, compression, drive, stereo width and output level. Compare the mix with bypass or undo all three changes together.
- [MCP clients](docs/MCP.md#lada-wave-and-effects-for-agents) can browse Wave patches, assign or edit them, change all three FX scopes and preview a pan curve in a draft. Plug-in state stays out of the score summary.

### Changed

- **[Continuum Roll](docs/EDITOR.md#continuum-roll)** now lays time and pitch on a horizontal plane. Choose **Volume** or **Pan**, adjust the brush radius and drag up or down. Hold **⌘** or **Ctrl** and drag to turn or tilt the view. Press **Esc** to return to pitch.
- The volume plane starts at **80** with room to boost. Pan starts at **0**. Pull down for left and up for right. Earlier curves keep playing and remain editable under **H**.
- New standalone tracks start with Wave sounds. Existing sessions keep their instruments. The 1,024 classic and acoustic sounds remain available.
- The English and Russian guides include illustrated lessons on Wave, mixing and the new brush. **Lada-Wave.zip** pairs the editable 19 EDO opening study with a stereo 24-bit WAV.

### Compatibility

- For scores using Wave, per-track plug-in state, pan curves or FX, use version 1.11 or newer in both editors. Save a separate copy before sharing with an older installation. Existing level curves still play at the same gain. MCP keeps 127 as unity, equivalent to 80 in the editor.
- Hosted instruments require compatible local plug-ins, patches and licenses. Check the list on first playback after opening a standalone score, then use **Connect & play**. A dedicated instrument's stereo return follows the most recent active note. Use separate tracks for independent returns.
- MIDI output carries performance data. To hear the audio effects, render inside Lada or the DAW. macOS 13 or later is required. Both Universal downloads are ad hoc signed without Apple notarization.

## [1.10.0] - 2026-12-30

### Added

- **[Continuum Roll](docs/EDITOR.md#continuum-roll)** in Lada and Lada Roll. Press **6** to draw a melody between the rows, reshape part of a stroke or cut a gap. Both views share notes, selection and undo.
- Choose **Parameter +** to edit one sound curve in depth. Change volume, bass EQ, treble EQ, compression, drive, pressure or brightness on a stroke, a selection or a time slice. Press **Esc** to return to pitch. Every curve continues to play.
- Independent time, pitch and depth grids and zoom controls. **⌥6** accepts exact coordinates. A supported pen can write volume as you draw.
- **Assist** can anchor the ends of a stroke to the scale or to a nearby interval above the bass. New strokes soften same-track unisons during playback. Disable this on the selection for intentional doubling.
- [Lada Roll routing](docs/FL-STUDIO.md#route-continuum-roll-to-a-synth) to the stereo return, MIDI controllers or an automatable parameter of a hosted VST3. The return and named parameters are shared. Independent bends and controllers need separate channels and a compatible synth.
- MCP clients can [draw and shape a draft](docs/MCP.md#continuum-roll-for-agents) with `stroke` and `depth`. Request one `axis` from `piano_roll` to see its graph and read the values at the edges of the visible range.

### Changed

- The step roll’s **Curves** editor includes the five new sound controls. Splitting, stretching and reversing notes retain their expression.
- MIDI export marks Lada controller assignments so importing a Lada file can recover its sound curves. Other senders’ CC80–83 leave the new controls untouched. Keep a **.lada** copy for full precision.

### Compatibility

- Existing scores open in 1.10. Older versions can reject files containing new sound controls or unison settings. Keep a copy before saving over a shared score.

## [1.9.0] - 2026-12-30

### Added

- **Next note** in Lada and Lada Roll plays the end of a phrase with up to four continuations from your scale. Select a note and press **⌥N**. Try the numbered choices in solo or in the mix, press **0** to stop and **Enter** to insert. **Esc** leaves the score untouched.
- The new note keeps the previous note’s length and velocity. Three evenly spaced attacks set the pulse. Otherwise Lada rounds the last note’s length up to the grid to place the next attack. The intervals in cents account for pitch bends.
- **Shift+Enter** inserts one note and offers the next choices in the same listening mode. One undo removes the most recent note and any bars added with it.
- **Between** connects two existing pitches across a short rest. Hear the note on each side before you insert. In 24 EDO, try two 50-cent steps from A4 to A♯4. [Connect two notes](docs/EDITOR.md#connect-two-notes)
- Right-click **Listen** to reach **Next note** when a DAW captures the shortcut. Lada Roll uses the host tempo and plays through the current output.
- MCP clients can call `tuning` with the current `revision`, a `selection` and the grid size in ticks (`next_unit`). Each entry in `five_notes.next.choices` includes the signed interval, frequency and edits to try in a draft.

## [1.8.0] - 2026-12-30

### Added

- **Insert after** in **Phrase variations** plays the original and its answer back to back. Listen against the backing tracks, then insert the whole answer with one click. Lada protects occupied passages and extends the project when needed. One undo removes the copy and restores the previous length.
- Drag a selected chord or press **↑** or **↓** to hear notes that start together. The preview keeps their velocity and fine tuning. Lada Roll checks the available MIDI channels before sounding the chord.
- The piano roll shows how far you have moved a note in cents. In unequal tunings the value follows the actual interval between the two rows.
- **Neighbor tone** in **Phrase variations** moves the middle of three repeated notes and returns to the original pitch. In 24 EDO, try **0 → +50 → 0 ¢**. Lada Roll follows the host tempo. MCP clients can audition the same edit with `tuning` and `five_notes.neighbor.edits`.
- The MCP `repeat` edit copies selected notes to a free tick range. Pass a variation ID from `tuning`, `neighbor`, `approach` or `original`. The copy has new note IDs and retains timing, velocity and expression.
- **Map** in the MCP review panel shows pitch changes in cents. The `piano_roll` tool reports the change at the attack and the largest signed difference along each matching note, with details for up to 16 notes in view.
- Switch takes above the map without scrolling. Press **1** for the original, **2–5** for proposals and **0** to stop. The feedback field keeps normal text input.

### Fixed

- The MCP review now names unequal tunings on new takes. A Pythagorean scale and just major previously both appeared as 7 EDO.
- Switching to **One note** keeps the note you just auditioned with **Pitch approach** or **Neighbor tone**. The comparison and action buttons fit in a compact 840 × 500 plug-in window even with six choices.
- The drag readout and footer now agree on the frequency under the pointer, including pitch bends. Long tuning names keep the zoom and note actions within reach in narrow windows.
- Note lengths, tempo positions and timing offsets use the right tick units in English and Russian. The English editor previously labeled some tick counts as bars.

## [1.7.0] - 2026-12-30

### Added

- Play **Z X C V B N** in **Five notes**, then click a scale to hear the same rhythm at different pitches. The six keys also work with the mouse. **Insert** keeps the notes at the cursor. **Draw** keeps the scale for writing by hand.
- **One step** in the tuning picker plays A4, the next row up and A4 again through the selected instrument. It works before the first note is written.
- **A/B** in **Phrase variations** alternates the original and a variation on each loop. The editor and Lada Roll show which version is playing. **Apply** keeps the chosen change even while you hear the original.
- MCP clients can compare two drafts or a draft against the score with `compare_to`. `preview` returns one WAV with separate meters and an exact cue for B. `piano_roll` highlights changes from the same reference.
- Pass a keyboard `pattern` to MCP `tuning` to get a phrase edit for each five-note scale. The choices include the signed steps under the six keys in the editor.

### Changed

- The tuning picker fits all 29 presets above the action buttons in an 840 × 500 window. Options for remapping and comparing existing notes appear once the project has notes.

### Fixed

- Clicking the bar and beat display now opens the position field even if the transport refreshes during the click.
- In Lada Roll, the cursor now stays on the next grid step after entering a chord while the host suspends audio processing. Moving the cursor just before auditioning a change no longer cancels the comparison.
- MCP piano roll comparisons now flag a change between tunings with the same number of steps, such as just major and Pythagorean. The response includes the target temperament.

## [1.6.0] - 2026-12-30

### Added

- **One note** in **Phrase variations** keeps the entire selection playing while you change one pitch or bend. Move the highlight with **←** and **→**. MCP clients can pass `selection.focus_id` to `tuning` and use the neighbouring IDs in `five_notes.focus`.
- Lada Roll flags the first bar and beat where overlapping MIDI notes would cut each other short. Open **Note cut** to review a channel layout for the written part. You can try it in the settings form before applying it.
- **Follow bass** in **Phrase variations** compares thirds and sevenths above a moving bass. Pick a reference track and audition the changes in the mix. The bass and the project root stay in place. MCP clients can pass `selection.bass_track` to `tuning` and check `five_notes.bass.covered`.
- **Test** in Lada Roll shows the target and measured interval from the test tone or a directly hosted synth. The display includes both frequencies, the difference in cents and a hint when the pitch is unstable. The check runs locally with the transport stopped.

### Changed

- Lada Roll plays note moves, slides, motifs, harmony, tuning comparisons and typed or drawn phrases through the selected instrument or MIDI output. Comparisons use the host tempo, preserve track channels and return to the original cursor when they finish.

### Fixed

- **Stop** and **0** stay available while a stopped host is waiting to run the first block of a phrase comparison. Cancelling a queued variation keeps it silent when the host resumes.
- Piano roll column headings keep their spacing in compact windows. The Russian plug-in now labels the track velocity control in Russian.

## [1.5.0] - 2026-12-30

### Added

- **Pitch approach** lets you hear one sustained note bend into place within the phrase. Choose a note yourself or let Lada pick one from the selection. Existing bends and overlapping voices stay untouched. Works in the editor and Lada Roll, including coarse grids.
- **Phrase variations** can loop a selection without changing the saved loop. Press **1** for the original, the number beside a variation to hear it or **0** to stop. After applying a pitch approach, **H** opens its curve.
- Agents can preview an optional `five_notes.approach` from `tuning` with the same `bend` edit as the editor.
- **C to C keys** exports a playable AnaMark `.tun` for direct use in Omnisphere and other compatible synths. Click a key to audition its pitch in Lada or Lada Roll. The standalone map also works through CLI and MCP export.
- **Tuned MIDI** includes a matching `.tun` for each map alongside the Scala pair. This keeps notes outside the selected scale and lets parts span more than one map. Existing `scala` commands still work.
- Each bundle lists keys and frequencies from the actual part. Play them through a tuner to check the synth before recording.

### Fixed

- Lada Roll uses the host BPM to time single-note previews and the pitch editor's duration readout. An imported tempo map stays in the saved project.
- **Test** in Lada Roll schedules both tones on the audio clock. **MIDI panic** cancels the second tone even during the gap. Repeated clicks restart the pair cleanly.
- Exported tuning bundles include setup instructions in English and Russian. Scala keyboard files identify unequal tunings by name. Their scale descriptions use ASCII for compatibility with older readers.
- Links in the plug-in ZIP now open the full editor and build guides on GitHub. The two plug-in guides, their screenshots and the tuning tables remain available offline.

## [1.4.0] - 2026-12-30

### Added

- **C to C** keeps the familiar octave on a standard MIDI controller in Lada and Lada Roll. Play five notes on C D E G A or seven on the white keys. Click the illustrated keys to hear the current tuning.
- **Piano · C to C** puts the same fingering on two rows of a laptop keyboard. Press the key left of 1 to open the panel. Z and Q play roots an octave apart.
- Lada Roll can enter chords from a controller in either live keys mode. Stop the host, enable **Step input** and release all keys to advance. Each chord is undoable.
- Agents can request `tuning` with `octave: true` and `keyboard: {mode: "piano"}` to compare MIDI numbers, laptop keys and editor rows before suggesting a fingering.

### Fixed

- Notifications now appear above the performance keyboard so that recording prompts leave the keys visible.

## [1.3.0] - 2026-12-30

### Added

- **Five notes** lets you compare small pitch sets on the current instrument. Choose one to guide new pencil strokes and computer-keyboard notes in the editor or Lada Roll. Existing notes keep their pitches and expression. Press **F** to restore your usual grid.
- **Phrase variations** compares small pitch changes against the original selection, alone or with the surrounding mix. Notes that overlap on the same track stay in place. Apply a version in one undoable step.
- Agents can pass `revision`, `selection` and an optional `draft_id` to `tuning` for the same variations as ready-to-preview edits. An editor selection can be referenced by its session handle.
- MCP clients can request `tuning({five_notes: true})` for the same choices, with actual intervals from the chosen root. The optional `tonic` argument also works with keyboard and piano layouts.
- A [release command](docs/BUILD.md#assemble-a-release-from-a-commit) builds versioned archives from a Git commit and verifies them before distribution.

### Changed

- Lada Roll now sends scale previews, including Scala imports, to the selected synth or MIDI output. Closing the picker cancels scheduled notes.
- MCP advertises a more compact schema for editing operations while retaining the same operation names, required fields and bounds.

### Fixed

- In unequal tunings, the interval tooltips in the scale picker now follow changes to the root before you apply them.
- In **Channel per track** mode, Lada Roll warns when a preview would address a channel above 16. This prevents a different synth part on channel 16 from sounding by mistake.

## [1.2.0] - 2026-12-29

### Added

- First public release of Lada for macOS and the Lada Roll VST3 generator, with English and Russian interfaces and offline manuals.
- The piano roll supports 2–600 equal divisions, five unequal tunings, pitch curves and MIDI, MPE, Scala and WAV export.
- The local MCP server includes review mode for auditioning edits before applying them.
- [Downloadable examples](https://github.com/RPogodin/lada/releases/download/v1.2.0/Lada-examples.zip) include 23 scores. The [listening edition](https://github.com/RPogodin/lada/releases/download/v1.2.0/Lada-listen.zip) compares 21 pieces with 12 EDO.

[Unreleased]: https://github.com/RPogodin/lada/compare/v1.17.0...HEAD
[1.17.0]: https://github.com/RPogodin/lada/compare/v1.16.0...v1.17.0
[1.16.0]: https://github.com/RPogodin/lada/compare/v1.15.0...v1.16.0
[1.15.0]: https://github.com/RPogodin/lada/compare/v1.14.0...v1.15.0
[1.14.0]: https://github.com/RPogodin/lada/compare/v1.13.0...v1.14.0
[1.13.0]: https://github.com/RPogodin/lada/compare/v1.12.0...v1.13.0
[1.12.0]: https://github.com/RPogodin/lada/compare/v1.11.0...v1.12.0
[1.11.0]: https://github.com/RPogodin/lada/compare/v1.10.0...v1.11.0
[1.10.0]: https://github.com/RPogodin/lada/compare/v1.9.0...v1.10.0
[1.9.0]: https://github.com/RPogodin/lada/compare/v1.8.0...v1.9.0
[1.8.0]: https://github.com/RPogodin/lada/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/RPogodin/lada/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/RPogodin/lada/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/RPogodin/lada/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/RPogodin/lada/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/RPogodin/lada/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/RPogodin/lada/releases/tag/v1.2.0
