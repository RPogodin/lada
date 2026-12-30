# Lada MCP server

Lada exposes the same Rust engine as a local stdio server. Start with [the setup and review workflow](AGENT.md). The editor and server share a workspace. Score inspection, previews and exports also work with the editor closed. Cursor tracking, speaker transport and live audio require a running editor.

## Access modes

| Launch arguments | Tools | Capabilities |
| --- | ---: | --- |
| `mcp --wave --review-only` | 10 | Inspect, audition and propose Wave patches |
| `mcp --wave` | 12 | Also apply a Wave draft or save a copy to My sounds |
| `mcp --review-only` | 24 | Read the project, create temporary drafts, audition, propose takes and exchange audio |
| `mcp` | 31 | Also commit edits, restore versions, create projects, control playback, import and export |

Review mode requires `dry_run: true` for `edit`. It hides `new_score`, `checkpoint`, `undo`, `restore`, `export`, `transport` and `sound_import`. It still permits reading the score, writing incoming WAV files and rendering audio. It applies to that server process only. Use a separate workspace for an isolated session.

```sh
EDO=/Applications/Lada.app/Contents/MacOS/edo
"$EDO" tools --review-only
"$EDO" --workspace "$HOME/Music/Lada/Session" mcp --review-only
```

## Client protocol

Send one UTF-8 JSON-RPC object per line. The input line limit is 8 MiB. A standard client can initialize with `2025-11-25`, send `notifications/initialized` and use `tools/list`, `tools/call`, `resources/list` and `prompts/list`. Lada also implements `server/discover` for `2026-07-28`. Use the running server’s advertised schemas. The executable prints them with `edo tools` or `edo tools --review-only`.

Tool results include `structuredContent` and a text representation. Check `isError` before consuming a result. Preview and image calls can include additional media blocks. Match concurrent replies by request ID. The server recognizes cancellation notifications for long operations.

## Tool reference

Start with the smallest view that answers the musical question. Use `score` with `limit: 0` for a summary. Page at a fixed revision using `offset` and `limit`, up to 500 notes at once. Filter by track, note ID or half-open interval `[from,to)`.

| Tools | Purpose |
| --- | --- |
| `score`, `studio` | Score, editor cursor, selection, loop, recording state and changes |
| `tuning`, `instruments` | Pitch grids, ratios, keyboard layouts, Scala fitting, patches and saved tones |
| `analyze`, `tempo`, `automation` | Music analysis and timeline inspection |
| `motif`, `counterline`, `intonation` | Search, variations, second voices and intonation plans |
| `collaboration`, `propose` | Human brief, pending takes, feedback and proposals |
| `edit`, `piano_roll`, `preview`, `levels` | Draft edits, PNG view, WAV audition and measurements |
| `new_score`, `checkpoint`, `versions`, `restore`, `undo` | Workspace history and recovery |
| `export`, `transport` | Write to exports or request playback in the running editor |
| `sound_brief`, `sound_inbox`, `sound_receive` | Describe a target and inspect or deliver WAV files |
| `sound_transfer`, `sound_live` | Concurrent WAV transfer and accepted local PCM sessions |
| `sound_transcribe`, `sound_preview`, `sound_import` | Analyze a single voice, audition a sample or attach it to a track |

Resources include `lada://session/score`, `lada://session/tuning`, `lada://guide/editing`, `lada://examples/index` and `lada://examples/window`.

## Time, pitch and revisions

Lada uses **960 ticks per quarter note**. A 4/4 bar spans 3,840 ticks. Track IDs start at 1. Note IDs identify notes across moves and edits. The editor’s `selection_id` can replace a long list of IDs when passed as `ids` with its revision. Use `studio` with `since` and `wait_ms` to wait for a change.

Step 0 is the project A4. A new equal grid can use `{"op":"settings","edo":24}`. Use `{"op":"settings","temperament":"slendro"}` for an unequal grid. Set `edo` alone to return to equal spacing even if the row count stays the same. For `new_score`, supply the matching row count alongside the unequal preset.

| Preset ID | Rows |
| --- | ---: |
| `just` | 7 |
| `pythagorean` | 7 |
| `meantone` | 12 |
| `slendro` | 5 |
| `pelog` | 7 |

Use `tuning` to get the preset cents array. For negative steps use floor division and a nonnegative remainder. The [pitch guide](tunings.md) describes the interval tables.

A transaction contains 1–256 ordered operations. Always read the current revision before editing. A dry run returns a draft for comparison without changing the score. A stale revision means another edit won the race. Read the updated score and reconsider the change. To submit a proposal, also read the current `review_id` from `collaboration`.

## Use the same five notes as the editor

Call `tuning` with `{"five_notes":true}` for the current grid and root, or with `{"edo":24,"tonic":0,"five_notes":true}` to explore a different grid without editing. In another grid the default root is row 0. An explicit `tonic` must be a row from 0 to `edo - 1`. It also sets the root for optional piano and keyboard maps.

Read `five_notes.choices`. Each item has a stable `id`, ascending relative `steps` and actual `cents` from the chosen root. The choices correspond to **Base** (`minor`), **Higher** (`lift`) and **Lower** (`low`). Duplicates disappear on coarse grids. Grids below five rows return an empty array.

In 24 EDO, `lift` gives `[0,7,10,14,20]`. Use `keys` for the six signed steps under **Z X C V B N** in the editor. For a root above the midpoint of the octave, the first key falls below A4. At `tonic:18`, those six keys are `[-6,1,4,8,14,18]`.

### Compare a keyboard pattern

Pass `revision` and `pattern` to `tuning`. Use the live score or supply its `draft_id`. Each item in `five_notes.choices` now has `edits` you can apply to the same parent with `edit(dry_run=true)`. These edits add a phrase in absolute rows. The score keeps its current root and scale.

Use `track`, `at` and `unit` as in a phrase edit. In `keys`, separate letters with spaces. A comma plays keys together, a dot is a rest, `:2` holds a cell for two units and `@83` sets its velocity. Uppercase and lowercase both work. Keep the text within 1,024 bytes. Pick a free region before trying the pattern. Pass the resulting draft IDs to [compare two versions](#compare-two-versions). The query uses only the pattern you supply.

### Compare selected notes without rewriting the melody

Pass the current `revision` and `selection` to `tuning`. The selection contains `track` and `ids`, either an array of note IDs or the `selection_id` returned by `studio` in the same session. Omit the grid and reference frequency. An optional `tonic` changes the analysis root only. To compare a temporary score, also pass its `draft_id`.

Read `five_notes.variations`. Each result includes the number of changed notes, pairs of old and new intervals in cents and a list of ordinary `shift` edits. An empty list means no third or seventh met the movement and contour constraints. Keep edits inside the selection.

For a moving reference, add the ID of an audible backing track, for example `"selection":{"track":1,"ids":[1,2,3,4],"bass_track":2}`. Read `five_notes.bass.covered` for the number of selected single notes with one steady lower voice throughout. Shifts, neighbour tones and pitch approaches use this subset. The intervals refer to grid rows above the closest row to each bass pitch. The `choices` scale list still refers to the specified tonic. Review the proposed edits in a draft with both tracks audible.

To vary one note while auditioning the whole passage, keep the selection and set `selection.focus_id` to `five_notes.focus.note`. Each returned variation changes only that ID. `previous` and `next` are neighbouring eligible IDs in time order, or `null` at the edges. `index` starts at 1. `count` counts eligible notes. If `focus` is absent, skip the individual comparison. A focused note can offer several alternatives.

For a repeated pitch, check the optional `five_notes.neighbor` even if `variations` is empty. Keep three consecutive unbent repeats in the selection. In 24 EDO, three notes at step 0 offer a single `shift` on the middle ID, from step 0 to 1. `note` identifies that ID, `cents` gives the signed change and `edits` holds the transaction. With `bass_track`, all three notes need coverage and the middle note can only go up.

Check `five_notes.approach` separately. It can be present even when no shift fits. The fields `note`, `start_cents` and `arrival_ms` describe one bend into the target pitch. Its `edits` contain a standard `bend` operation. A negative start approaches from below. Pass a single note ID if the musician has chosen the destination. If the field is absent, leave the existing expression alone.

1. Pick a variation and pass its `edits` to `edit` with `dry_run: true`, the same revision and the same parent draft if used.
2. Set `compare_to` to the parent draft ID and `draft_id` to the child ID in `preview`. Omit `track` to include the bass. Use the same pair for `piano_roll` and send the child to `propose`.
3. If the revision has changed, fetch the selection again and recalculate. No part of `tuning` changes the score or the editor's active grid.

### Insert an answer after the selection

Use `repeat` to copy only the selected IDs to a free span on their track. For example, after checking three repeated pitches at ticks 0, 240 and 480, pass `{"op":"repeat","track":1,"ids":[1,2,3],"at":960,"choice":"neighbor"}` in `edit.edits` with the same `revision`, optional `draft_id` and `dry_run:true`. Inspect the child draft with `piano_roll`. Expect three additions and zero modifications.

- `at` sets the first attack in absolute ticks. The full span through the last release must be clear. Whole bars are added when needed.
- Use `original`, a returned `variations[].id`, or `approach` or `neighbor` when offered. Pass the same `tonic`, `bass_track` and `focus_id` used for the comparison. Omit `host_bpm` to use the project tempo map. Lada Roll supplies its audition tempo here.
- The selected notes keep their relative timing and expression, including pitch curves. The variation is calculated at the source. Preview both statements in the mix to check the destination harmony. An unavailable choice or an overlap rejects the transaction.

### Offer one more note

Call `tuning` with `{"revision":7,"selection":{"track":1,"ids":[3]},"next_unit":240}`, using current IDs and revision. Add `draft_id` for an unsaved take. The grid is in ticks from 1 to 3840. Use the project's tuning, tonic and reference. Pass only `track` and `ids` in the selection.

Read `five_notes.next`. The last selected note is `anchor`. The `context` array lists the lead-in IDs. The new note begins at `at` and lasts `duration` ticks. Each item in `choices` has an `id` (`up`, `down`, `color` or `home`), a row `step`, signed `cents` from the last release, `hz` and ready-to-apply `edits`. Search by ID because the order and available choices vary.

To compare endings, pass each choice's complete `edits` to `edit` with `dry_run:true` on the same parent. A settings edit may extend the score. Compare the two child drafts in `preview` and check for a single addition in `piano_roll` against the parent. Offer the two drafts for review with `propose`. A stale revision or an occupied destination requires a fresh selection.

When the proposed note fits before a nearby single note, `arrival` is the ID of that following note. Each `to_arrival` is the signed interval in cents from the proposed pitch to its attack. A `between` choice connects the notes in one direction. Include the arrival when previewing. Its ID stays outside the edit.

## Compare two versions

Pass `compare_to: "score"` to hear the current score first, or pass a draft ID from this session and revision. This is A. B is the usual preview target, such as a new draft, edits on top of a draft, or a proposed take. The [worked example](#worked-example) uses the current score and one temporary edit. The same `compare_to` in `piano_roll` shows changes relative to A, including when both drafts contain tracks absent from the saved score.

`preview` returns one mono WAV. Both versions use the same tick range and their own tempo, gain and effects. Each can last up to six seconds plus 250 ms of release. A 100 ms silent gap separates them. Omit `to` for the longest common range within those limits. Choose a track that exists in both versions or omit `track` to hear both mixes.

Read `comparison.a` and `comparison.b` for `start_frame`, `frames` and separate stereo `levels`. Divide `comparison.b.start_frame` by `comparison.rate` (24,000 Hz) to cue B in the WAV. The meters use 48 kHz stereo before downsampling. Omit `compare_to` for a single preview of up to 12 seconds plus a three-second release.

In `piano_roll` comparisons, `pitch_changes_in_view` covers notes matched by ID that intersect the requested track and time window in either version. `count` and `max_abs_cents` cover all such notes whose sounding pitch changed. `notes` details up to 16, with the remaining count in `omitted`. New and deleted IDs appear in `changes_in_project` instead.

Each entry identifies the destination `track`, `id` and `start`. Positive deltas mean B is higher. `base_delta_cents` includes the tuning, A4 reference and fine offset. `attack_delta_cents` also includes the initial bend. `peak_delta_cents` is the signed difference with the largest magnitude along the full note. `peak_at` gives its first position as a fraction of duration, so a change of length alone leaves the pitch comparison unchanged.

## Give the player a fingering

Request `tuning` with `{"octave":true,"keyboard":{"mode":"piano"}}`. Include the current `revision` and an optional `draft_id` to check a proposed scale. This is a read-only query.

- `octave.keys` maps MIDI 0–127 to signed project steps at zero octave offset. A null value is outside the live range. Key 72 plays the tonic and key 60 plays it one octave lower. Add one `rows_per_octave` per transposed octave.
- `octave.steps` contains the twelve rows for keys 72–83. `degrees` is the number of source degrees. A short scale repeats some keys. A longer one uses twelve distinct degrees. If the requested grid differs from the score, all its rows are available.
- `keyboard.rows` lists the physical rows from the bottom. For each slot `10 * row + column`, use `keyboard.steps` for the pitch and `keyboard.midi_keys` for the matching controller key. Piano leaves six gaps among the forty positions. Skip null pitches. In this layout `x` and `y` are zero and `origin` selects a register for the root.

For **Higher** in 24 EDO at tonic 0, the pair **Z X** maps to MIDI 60 and 62, steps −24 and −17. The gap is seven steps, or 350 cents. When a pitch has duplicates, favour the white keys for a five- or seven-note line.

## Worked example

These ten objects are the **params** for successive `tools/call` requests. Run them in a **fresh disposable workspace in direct mode**. The second call replaces the active score there. In a real session, read all revisions and IDs from the server. The repository test `scripts/docs-smoke.py` extracts and executes the same calls.

1. Save a checkpoint at the initial revision.

```json
{"name":"checkpoint","arguments":{"revision":1,"name":"Before the study"}}
```

2. Create a four-bar 31 EDO score. This moves the project to revision 2.

```json
{
  "name": "new_score",
  "arguments": {
    "revision": 1,
    "title": "A short study",
    "edo": 31,
    "bars": 4,
    "bpm": 110
  }
}
```

3. Validate a scale and a short phrase. The null position is a rest. Six notes should appear in the dry-run analysis.

```json
{
  "name": "edit",
  "arguments": {
    "revision": 2,
    "dry_run": true,
    "diagnose": true,
    "edits": [
      {
        "op": "settings",
        "scale": [0, 5, 8, 13, 18, 21, 26]
      },
      {
        "op": "phrase",
        "track": 1,
        "at": 0,
        "unit": 240,
        "degrees": true,
        "steps": [0, 2, null, 4, 3, -1, 0],
        "lengths": [2, 1, 1, 3, 1, 2, 6],
        "accents": [8, -4],
        "gate": 0.82
      }
    ]
  }
}
```

4. Commit the phrase with a bend at the end of one note. The score advances to revision 3.

```json
{
  "name": "edit",
  "arguments": {
    "revision": 2,
    "label": "Opening phrase",
    "edits": [
      {
        "op": "settings",
        "scale": [0, 5, 8, 13, 18, 21, 26]
      },
      {
        "op": "phrase",
        "track": 1,
        "at": 0,
        "unit": 240,
        "degrees": true,
        "steps": [0, 2, null, 4, 3, -1, 0],
        "lengths": [2, 1, 1, 3, 1, 2, 6],
        "accents": [8, -4],
        "gate": 0.82
      },
      {
        "op": "bend",
        "track": 1,
        "ids": [4],
        "points": [
          {
            "at": 0.55,
            "cents": 0
          },
          {
            "at": 1,
            "cents": -38.71
          }
        ]
      }
    ]
  }
}
```

5. Hear the saved phrase first, then the same phrase with a temporary second voice at a 4/5 ratio. The second content block contains both passes in one WAV.

```json
{
  "name": "preview",
  "arguments": {
    "revision": 3,
    "compare_to": "score",
    "from": 0,
    "to": 3840,
    "edits": [
      {
        "op": "add_track",
        "name": "Second voice",
        "instrument": 401
      },
      {
        "op": "harmonize",
        "track": 1,
        "ids": [1, 2, 3, 4, 5, 6],
        "ratios": [
          "4/5"
        ],
        "exact": true,
        "destination": 2
      }
    ]
  }
}
```

6. Read the review. The fresh workspace has an empty review ID.

```json
{"name":"collaboration","arguments":{}}
```

7. Offer two ways to answer the phrase. The musician can compare the takes in the editor.

```json
{
  "name": "propose",
  "arguments": {
    "revision": 3,
    "review_id": "",
    "from": 0,
    "to": 7680,
    "takes": [
      {
        "name": "Echo",
        "description": "Different color and register",
        "edits": [
          {
            "op": "add_track",
            "name": "Answer",
            "instrument": 102
          },
          {
            "op": "develop",
            "track": 1,
            "destination": 2,
            "from": 0,
            "to": 3840,
            "at": 3840,
            "transpose": -8,
            "velocity_delta": -14
          }
        ]
      },
      {
        "name": "Mirror",
        "description": "Inversion around A4",
        "edits": [
          {
            "op": "develop",
            "track": 1,
            "from": 0,
            "to": 3840,
            "at": 3840,
            "invert_around": 0
          }
        ]
      }
    ]
  }
}
```

8. Read the summary again. The active score still has six notes at revision 3. Proposals are separate from accepted edits.

```json
{"name":"score","arguments":{"limit":0}}
```

9. Try a keyboard pattern in bar two without editing. In this 31 EDO score, the second pitch lands on row 8 in **Base** and row 9 in **Higher**. Check the `steps` in each returned phrase edit.

```json
{
  "name": "tuning",
  "arguments": {
    "revision": 3,
    "pattern": {"track": 1, "at": 3840, "unit": 240, "keys": "Z X:2 . Z,V@83"}
  }
}
```

## Wave MCP

In the standalone app, open **MCP → Connect MCP** and choose **Wave · Proposals only**. Copy the Codex command or JSON configuration. This starts a separate `lada-wave` server in the editor’s workspace. **Wave · Apply and save** also allows replacing an instrument on a track or saving a new library copy. The Wave profiles have no general score editor, transport, file import or export tools.

```sh
EDO=/Applications/Lada.app/Contents/MacOS/edo
"$EDO" tools --wave --review-only
"$EDO" --workspace "$HOME/Library/Application Support/Lada" mcp --wave --review-only
```

1. Read `score` with `{"limit":0}` for the revision, track IDs and tuning. Read `studio` for the active selection and `collaboration` for the musician’s brief.
2. Call `wave_search` with `{"query":"carbon"}` or request a complete factory patch with `{"id":8}`. Use `wave_parameters` for units, ranges and menu indices.
3. Call `wave_patch` with `{"revision":1,"track":1,"preset":8,"name":"Soft onset","set":{"punch":210,"attack":12}}`. Substitute the current IDs. The response includes a `draft_id`. Omit `preset` to keep a track’s Wave sound and change only the keys in `set`. Include an earlier `draft_id` to branch it. With only `track` and `revision`, this tool reads the sound. Imported wavetables stay in place and the reply reports their frame counts.
4. Use `wave_audition` with `{"revision":1,"track":1,"draft_id":"DRAFT","steps":[-24,-23,0],"chord":true,"duration":480}` in a 24 EDO project. Replace `DRAFT` with the returned ID. The tool plays one to eight steps, even on an empty track. It keeps the project tuning, base BPM, track effects and master. It ignores written notes, tempo changes and track automation. The response includes a mono WAV, exact frequencies and stereo levels.
5. Hear the actual phrase with `preview` or check `levels`. Use `compare_to` with another draft ID or `"score"`. Read `collaboration` again and send `propose` with the current `review_id` and one to four takes. Each take needs a `draft_id`, `name` and `description`.
6. In direct Wave mode, `wave_apply` takes only `revision` and `draft_id`. It replaces the source on the affected tracks. Use it when the musician has chosen a sound. The eight latest drafts belong to this session and revision. A new revision requires a fresh draft.

### Compare Wave intervals

Find the Twin Pines preset via `wave_search` with `{"query":"interval 3:2"}`. Read `wave_parameters.intervals` for ratio names and targets in cents. Try `wave_patch` with `{"revision":1,"track":1,"preset":193,"set":{"snap_b":false}}` and the live revision. Branch a second draft with the first `draft_id`, omit `preset` and set `{"snap_b":true}`. This keeps `tune` fixed as the target while B follows the nearest project interval per key.

For a custom ratio use `"set":{"ratio":"13:8","snap_b":false}`. The editor and server both accept `13/8`. The range is 1:4 to 4:1. Supply either `ratio` or `tune` per call. The reply stores the target in cents. When you omit `snap_b` the current tracking mode remains in effect.

Give `wave_audition` the first ID in `compare_to` and the second in `draft_id`, for example `{"revision":1,"track":1,"compare_to":"FIRST","draft_id":"SECOND","steps":[0,3],"duration":480}`. One WAV plays A then B with a 100 ms gap. Allow up to six seconds of notes per side. Read `comparison.a` and `comparison.b` for `start_frame`, `frames`, stereo `levels` and pitches. Use `compare_to: "score"` only if the track already uses Wave. The arrays `hz`, `b_hz` and `interval_cents` follow the order of `steps` and report nominal pitches before modulation. Read `grid_steps` for the nearest signed step count and `grid_delta_cents` for the grid interval minus `target_cents`, even when tracking is off. In 19 EDO, the tracked fifth spans 11 steps. In unequal tunings, check several keys. Use `mix` above zero to hear B directly. Both profiles can propose the two takes. A take that changes only one track's Wave source includes `wave_track` in its review summary. The musician can open it in **Wave**, test the keys and save a personal copy before accepting the submitted version in **MCP**.

### Work with My sounds

Both Wave profiles can use `wave_search` with `{"saved":true,"query":"glass"}`. Pass a returned `saved_id` instead of `preset` to `wave_patch`. For example, `{"revision":1,"track":1,"saved_id":"ID","set":{"cutoff":1800}}` creates a draft from a saved sound. Hidden sounds and other instruments stay out of these results.

In direct Wave mode, after the musician approves a copy, call `wave_save` with `{"revision":1,"draft_id":"DRAFT","track":1,"name":"Glass at dusk","tags":"slow keys"}`. The response includes a new `saved_id`. Tags are optional. The score revision stays unchanged. Use this before `wave_apply` if both operations are requested.

For an existing full Lada connection, `instruments` also supports `{"source":"wave","revision":1,"track":1,"id":8,"set":{"cutoff":1600}}`. Omit `id` to tweak the existing Wave patch. Reuse the resulting draft with the familiar preview and review tools.

## Lada Wave and effects for agents

10. Read `score` and use the actual revision, track and note IDs. Call `instruments` with `{"source":"wave","query":"carbon"}`. Fetch a complete patch with `{"source":"wave","id":8}`. Wave uses its own 1–208 preset IDs. The following draft sets Carbon 808, cuts a mid frequency on one note, narrows the track and reduces master gain.

```json
{
  "name": "edit",
  "arguments": {
    "revision": 3,
    "dry_run": true,
    "diagnose": true,
    "edits": [
      {"op":"wave","track":1,"preset":8},
      {"op":"effects","track":1,"ids":[1],"settings":{"mid":-3,"mid_hz":850,"q":1.2}},
      {"op":"effects","track":1,"settings":{"width":89,"ratio":2.5,"threshold":-16}},
      {"op":"effects","settings":{"cut":32,"trim":-1}}
    ]
  }
}
```

- Use either `preset` or `patch` in a `wave` edit. A patch replaces the sound. To preserve other settings, start with the returned object and change individual fields. For example, set `tune` to 1200.5 cents. `a` and `b` index the returned shapes from 0. `to_a` and `to_b` set the morph destinations, with 16 for automatic. `draw` takes 16 harmonic levels from 0 to 100. Use `lfo:5` and 16 values from −100 to 100 in `cycle` for custom modulation.
- A source value of 16 selects the wavetable imported in that oscillator. Keep the corresponding `table_a` or `table_b` string unchanged when editing a patch. Destination 16 sweeps its frames. A destination of 0–15 blends from the first frame to that shape.
- In `effects`, `track` plus `ids` targets individual notes. A track alone selects the bus. Omit both for the master. Each edit replaces a strip. Use `settings:{}` to reset. For bypass, copy `fx` and change only `bypass`. Inspect the result with `score`, `levels` and `preview` using the draft ID and the same revision.
- A hosted instrument appears in the track's `external` summary. Its private state and editor stay in the local host. The MCP process cannot load third-party code or render disconnected plug-ins. Preview a Wave draft or use the desktop export with the plug-in connected.

## Continuum Roll for agents

11. Continue the disposable example by drawing a stroke in the empty third bar. Raise the volume and pan the middle of the stroke to the right. Both sound edits apply to all strokes intersecting their range on track 1. This draft leaves revision 3 intact.

```json
{
  "name": "edit",
  "arguments": {
    "revision": 3,
    "dry_run": true,
    "diagnose": true,
    "edits": [
      {"op":"stroke","track":1,"points":[[7680,0],[8160,53.75],[8640,50]],"tolerance":0},
      {"op":"depth","track":1,"axis":"level","points":[[7680,45],[8000,127],[8640,72]]},
      {"op":"depth","track":1,"axis":"pan","points":[[7920,64],[8400,99]]}
    ]
  }
}
```

- `stroke` takes 2–4,096 pairs of absolute ticks and cents from project A4 (−6,000 to +4,800). Ticks must increase. `tolerance` is the maximum simplification error in cents, default 0.5, range 0–25. The optional `fit_bass` adjusts the ends by at most 22 cents. New strokes use velocity 96 and `blend:true` for nearby unisons. Set `replace` to an existing note ID to keep its velocity and modulation unless overridden. A long bend can require adjoining notes. The first retains the ID. Read back the score before targeting a segment.
- `depth` uses absolute ticks and one `axis` per edit. In the editor's 3D view, `level` and `pan` are scaled for musicians. For the API, use 0–201.6125 for `level` with 127 at unity (displayed as 80). For `pan`, use 0 left, 64 center, 127 right. All other axes use 0–127. Neutral values are 64 for `low`, `high` and `slide`, and 0 for `compress`, `drive` and `pressure`. Supply `ids` for a stroke or selection. Omit them for the whole track at those ticks. A single point sets a handle, two or more replace the painted interval, and an empty array clears this axis on explicit IDs only. At a shared boundary a single point without IDs belongs to the new attack.
- The underlying note stores `modulation` as arrays of `{at,value}` per axis, where `at` is a fraction of duration from 0 to 1. Allow up to 64 internal points plus endpoints per curve. A compact `score` lists these under `modulation_by_id`.
- Use the returned `draft_id` and revision with `preview` and `piano_roll`. Add `"axis":"level"` to the latter for a plot and up to 16 visible curves in `depth.curves`, clipped to the requested tick window. Omit the axis for pitch only. In a linked desktop session, `studio.editor.view.continuum` reports pitch range, snap settings, scope and the active axis. To work with a DAW instance, transfer a **.lada** file. The desktop session does not control the DAW's plug-in window.

## Audio transport

For a small WAV, `sound_receive` takes standard base64 up to 5 MiB before encoding. Have client code encode the bytes. For a larger transfer, use `sound_transfer` in one connection. Upload with `begin`, `push` and `finish`. Render concurrently with `render` and `read`. Track offsets in decoded bytes, limit blocks to 256 KiB and release the outgoing render with `close`. Maximum upload is 80 MiB. Output is stereo, 48 kHz, 24-bit PCM.

The [Python client](../scripts/sound-duplex.py) uses the standard library. Run it from a built checkout, or find it under `Lada.app/Contents/Resources/scripts`. Supply your own authorized sample.

```sh
python3 -I scripts/sound-duplex.py --info
python3 -I scripts/sound-duplex.py --upload tone.wav --name glass \
  --output first-bar.wav --from-tick 0 --to-tick 3840
```

For simultaneous live input and output, initialize an MCP session, send `sound_live` with `action: "offer"` and wait for acceptance via `status`. Use `exchange` with the session ID. Each direction carries up to 32 blocks of 256 stereo PCM16LE frames at 48 kHz. Only the musician can start recording the return. See [Live PCM exchange](AGENT.md#live-pcm-exchange).

## Files and recovery

`export` accepts a name without a path or extension and writes under the workspace’s `exports` directory. Formats include `wav`, `mid`, `mid1`, `stems`, `midstems`, `mpe`, `tun`, `scl`, `kbm`, `scala` and `lada`. Check the revision returned with the file. A portable project includes its imported audio. Obtain the musician’s consent before sharing any such file outside the local workspace.

Use `format: "tun"` to [play the current scale directly](EDITOR.md#play-a-scale-in-omnisphere). It writes an AnaMark keyboard for all 128 keys. MIDI 72 is the project root. As with `scl`, `kbm` and `lada`, omit track and range. For [an existing part](EDITOR.md#transfer-a-melody-to-a-synth), use `format: "scala"` and read `mapping.json`. Each map includes `tun` alongside `scl`, `kbm` and `parts`. Load only the matching tuning for that map. The ordinary `mid` and `mid1` formats already encode the tuning with pitch bends.
