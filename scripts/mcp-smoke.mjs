// Pass MCP_SDK pointing at the @modelcontextprotocol/sdk v1 dist/esm directory
// or install the SDK in a development environment. The app itself needs no Node.
import assert from 'node:assert/strict';
import { mkdtemp, rm, stat, readFile, copyFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { tmpdir } from 'node:os';
import { execFileSync } from 'node:child_process';
import qaTones from './qa-tones.cjs';
import waveMcp from './qa-wave-mcp.mjs';
import riftMcp from './qa-rift-mcp.mjs';
const sdk = process.env.MCP_SDK || '@modelcontextprotocol/sdk';
const { Client } = await import(sdk + '/client/index.js');
const { StdioClientTransport } = await import(sdk + '/client/stdio.js');
const dir = await mkdtemp(join(tmpdir(), 'lada-client-'));
const client = new Client({ name: 'Lada QA', version: '1' }, { capabilities: {} });
const call = async (name, args = {}) => {
  const v = await client.callTool({ name, arguments: args });
  assert.ok(!v.isError, name + ' ' + v.content[0].text);
  return v.structuredContent ?? JSON.parse(v.content[0].text);
};
try {
  await client.connect(
    new StdioClientTransport({
      command: resolve(process.argv[2] || 'target/debug/edo'),
      args: ['mcp', '--workspace', dir],
    }),
  );
  const { tools } = await client.listTools();
  assert.equal(tools.length, 31);
  assert.ok(JSON.stringify(tools).length < 60000);
  const defs = (name) => tools.find((t) => t.name === name).inputSchema.$defs;
  assert.deepEqual(
    defs('preview').Edit.properties.op.enum,
    defs('edit').Edit.oneOf.map((v) => v.properties.op.const),
  );
  assert.equal((await client.listPrompts()).prompts.length, 3);
  const resources = await client.listResources();
  assert.equal((await client.listResourceTemplates()).resourceTemplates.length, 1);
  const study = await client.readResource({ uri: 'lada://examples/159' });
  assert.equal(JSON.parse(study.contents[0].text).edo, 159);
  const song = JSON.parse((await client.readResource({ uri: 'lada://examples/window' })).contents[0].text);
  assert.equal(song.edo, 31);
  assert.equal(song.bars, 32);
  assert.equal(song.tracks.flatMap((t) => t.notes).length, 621);
  for (const r of resources.resources)
    assert.ok((await client.readResource({ uri: r.uri })).contents[0].text);
  const { revision } = await call('score', { limit: 0 });
  {
    const shift = defs('edit').Edit.oneOf.find((o) => o.properties.op.const === 'shift');
    assert.equal(shift.properties.ids.$ref, '#/$defs/Ids');
    assert.equal(defs('edit').Ids.anyOf[1].$ref, '#/$defs/Selection');
    const first = await call('score', { revision, track: 1, limit: 3 });
    const ids = first.notes.map((v) => v.note.id);
    const op = { op: 'shift', track: 1, ids, steps: 1, cents: 3.75, ticks: 31, velocity: -5 };
    const draft = await call('edit', { revision, dry_run: true, edits: [op] });
    const moved = await call('score', { revision, draft_id: draft.draft_id, ids });
    assert.equal(moved.notes.length, 3);
    for (const { note: n } of moved.notes) {
      const before = first.notes.find((v) => v.note.id === n.id).note;
      assert.deepEqual(n, {
        ...before,
        step: before.step + 1,
        fine: before.fine + 3.75,
        start: before.start + 31,
        velocity: before.velocity - 5,
      });
    }
    for (const args of [
      { action: 'audition' },
      { action: 'audition', track: 1, ids: [] },
      { action: 'audition', track: 1, ids: [ids[0], ids[0]] },
      { action: 'play', track: 1 },
      { action: 'audition', track: 1, ids, at: 0 },
    ])
      assert.ok((await client.callTool({ name: 'transport', arguments: { revision, ...args } })).isError);
    for (const invalid of [{ ticks: -1 }, { steps: 9000 }, { ids: [] }, { cents: 144 }]) {
      assert.ok(
        (
          await client.callTool({
            name: 'edit',
            arguments: { revision, dry_run: true, edits: [{ ...op, ...invalid }] },
          })
        ).isError,
      );
    }
    assert.deepEqual((await call('score', { revision, ids })).notes, first.notes);
  }
  assert.equal((await call('instruments', { source: 'saved' })).total, 0);
  const localPreset = JSON.parse(
    execFileSync(resolve(process.argv[2] || 'target/debug/edo'), ['ui-stdio', '--workspace', dir], {
      encoding: 'utf8',
      input:
        JSON.stringify({
          id: 1,
          method: 'presetSave',
          args: { revision, voice: { kind: 'track', track: 2 }, name: 'Медь', tags: 'тестовое соло' },
        }) + '\n',
    }),
  );
  assert.ok(localPreset.value?.preset, JSON.stringify(localPreset));
  const listing = await call('instruments', { source: 'saved', query: 'СОЛО' });
  assert.equal(listing.total, 1);
  assert.equal(listing.instruments[0].preset, localPreset.value.preset);
  const personalized = await call('instruments', { preset: localPreset.value.preset, revision, track: 1 });
  assert.equal(personalized.committed, false);
  assert.equal(personalized.tracks[0].sound, 'Медь');
  assert.equal(personalized.tracks[0].instrument, personalized.tracks[1].instrument);
  assert.notEqual((await call('score', { limit: 0 })).tracks[0].sound, 'Медь');
  const revised = await call('edit', {
    revision,
    draft_id: personalized.draft_id,
    dry_run: true,
    edits: [{ op: 'track', track: 1, pan: -0.5 }],
  });
  assert.equal(revised.tracks[0].sound, 'Медь');
  assert.equal(revised.tracks[0].pan, -0.5);
  const resound = await call('instruments', {
    preset: localPreset.value.preset,
    revision,
    track: 3,
    draft_id: revised.draft_id,
  });
  assert.equal(resound.tracks[2].sound, 'Медь');
  assert.equal(resound.tracks[0].pan, -0.5);
  const contour = {
    op: 'contour',
    track: 1,
    points: [
      [0, 1],
      [480, 4.35],
      [960, 8],
      [1440, 3.8],
      [1920, 1],
    ],
  };
  const glide = await call('edit', { revision, dry_run: true, edits: [contour] });
  const steps = await call('edit', {
    revision,
    dry_run: true,
    edits: [{ ...contour, unit: 240, scale: true, gate: 0.8 }],
  });
  assert.ok(steps.matching_notes > glide.matching_notes);
  assert.equal((await call('score', { limit: 0 })).revision, revision);
  assert.ok(
    (
      await client.callTool({
        name: 'edit',
        arguments: {
          revision,
          dry_run: true,
          edits: [
            {
              ...contour,
              points: [
                [12, 0],
                [12, 3],
              ],
            },
          ],
        },
      })
    ).isError,
  );
  const contrast = (await call('analyze', { revision, contrast_edo: 12 })).contrast;
  {
    const first = await call('score', { revision, track: 1, limit: 4 });
    const motif = { track: 1, ids: first.notes.map((n) => n.note.id) };
    const hits = await call('motif', { revision, motif, find: { mode: 'similar', limit: 1 } });
    assert.equal(hits.next_offset, 1);
    assert.equal(hits.count, 3);
    const rest = await call('motif', { revision, motif, find: { offset: hits.next_offset } });
    assert.equal(rest.matches.length, 2);
    const used = new Set(motif.ids);
    for (const h of [...hits.matches, ...rest.matches]) {
      for (const i of h.ids) {
        assert.ok(!used.has(i));
        used.add(i);
      }
    }
    const copied = await call('edit', {
      revision,
      dry_run: true,
      edits: [{ op: 'clone_track', track: 1, empty: false }],
    });
    const mirrors = await call('motif', {
      revision,
      motif,
      draft_id: copied.draft_id,
      find: { mode: 'exact', track: 5 },
    });
    assert.equal(mirrors.draft_id, copied.draft_id);
    assert.equal(mirrors.matches[0].score, 100);
    assert.equal(mirrors.matches[0].track, 5);
    assert.equal(mirrors.matches[0].from, 0);
  }
  assert.equal(contrast.from_edo, 19);
  assert.ok(contrast.passages.length && contrast.passages.length <= 3);
  const firstExample = contrast.passages[0].examples[0];
  assert.ok(Math.abs(firstExample.shift_cents) >= 1);
  assert.equal((await call('analyze', { revision, contrast_edo: 19 })).contrast.moved, 0);
  assert.ok((await client.callTool({ name: 'analyze', arguments: { revision, contrast_edo: 601 } })).isError);
  const five = (await call('tuning', { edo: 24, five_notes: true, tonic: 17 })).five_notes;
  assert.equal(five.tonic, 17);
  assert.deepEqual(five.choices.map((item) => item.id), ['minor', 'lift', 'low']);
  assert.deepEqual(five.choices[1].steps, [0, 7, 10, 14, 20]);
  assert.deepEqual(five.choices[1].cents, [0, 350, 500, 700, 1000]);
  assert.deepEqual((await call('tuning', { edo: 4, five_notes: true })).five_notes.choices, []);
  const just = await call('tuning', {
    temperament: 'just', tonic: 5, five_notes: true, octave: true, keyboard: {mode: 'piano'},
  });
  assert.equal(just.octave.degrees, 7);
  assert.deepEqual(just.octave.steps, [5,5,6,6,7,8,8,9,9,10,10,11]);
  assert.equal(just.octave.keys.length, 128);
  assert.equal(just.octave.keys[0], null);
  assert.equal(just.octave.keys[60], -2);
  assert.equal(just.octave.keys[72], 5);
  assert.equal(just.keyboard.midi_keys.filter(k => k != null).length, 34);
  assert.deepEqual(just.keyboard.steps, just.keyboard.midi_keys.map(k=>k==null ? null : just.octave.keys[k]));
  assert.ok(just.five_notes.choices.length);
  for (const { steps, cents } of just.five_notes.choices) {
    for (const [i, step] of steps.entries()) {
      const row = step + 5;
      const interval = just.preset.cents[row % 7] + (row >= 7 ? 1200 : 0) - just.preset.cents[5];
      assert.ok(Math.abs(cents[i] - interval) < 1e-8);
    }
  }
  assert.ok((await client.callTool({ name: 'tuning', arguments: { edo: 24, tonic: 24, five_notes: true } })).isError);
  const piano = (await call('tuning', { piano: true, edo: 159 })).piano;
  assert.equal(piano.edo, 159);
  assert.equal(piano.layout.folded, true);
  assert.equal(piano.fold_steps.length, 12);
  const edo19 = (await call('tuning', { piano: true, edo: 19 })).piano;
  assert.equal(edo19.spelling.sharp, 1);
  assert.equal(edo19.spelling.names[6], 'C♯5');
  assert.equal(edo19.spelling.names[7], 'D♭5');
  const named = await call('edit', {
    revision,
    dry_run: true,
    edits: [
      { op: 'clone_track', track: 1, empty: true },
      { op: 'phrase', track: 5, at: 0, unit: 240, steps: 'A4 . C#5 Db5 | C5^ -19,0,E5:2@111' },
    ],
  });
  const line = await call('score', { revision, draft_id: named.draft_id, track: 5 });
  assert.deepEqual(
    line.notes.map((n) => n.note.step),
    [0, 6, 7, 6, -19, 0, 11],
  );
  assert.deepEqual(
    line.notes.map((n) => n.name),
    ['A4', 'C♯5', 'D♭5', 'C♯5', 'A3', 'A4', 'E5'],
  );
  assert.equal(line.notes.at(-1).note.velocity, 111);
  {
    const ids = line.notes.slice(0, 4).map((n) => n.note.id);
    const connected = await call('edit', {
      revision,
      draft_id: named.draft_id,
      dry_run: true,
      edits: [{ op: 'glide', track: 5, ids, ticks: 96, gap: 480, tie: true }],
    });
    const tied = await call('score', { revision, draft_id: connected.draft_id, track: 5 });
    assert.equal(tied.notes.length, 4);
    assert.equal(tied.notes[0].note.id, ids[0]);
    assert.ok(tied.notes[0].note.bend.length > 3);
    assert.equal(tied.notes[0].note.duration, line.notes[3].note.start + line.notes[3].note.duration);
    assert.ok(
      (
        await client.callTool({
          name: 'edit',
          arguments: {
            revision,
            draft_id: named.draft_id,
            dry_run: true,
            edits: [{ op: 'glide', track: 5, ids, ticks: 0 }],
          },
        })
      ).isError,
    );
  }
  const morph = await call('edit', {
    revision,
    dry_run: true,
    edits: [
      {
        op: 'morph',
        tracks: [1],
        anchor: 0,
        target_edo: 12,
        points: [
          { tick: 0, value: 1 },
          { tick: 3840, value: 0 },
        ],
      },
    ],
  });
  const blended = await call('score', { draft_id: morph.draft_id, revision, track: 1, limit: 40 });
  assert.ok(blended.notes.some((x) => x.note.bend?.length > 0));
  assert.ok((await call('score', { limit: 0 })).revision === revision);
  const chord = await call('intonation', { revision, at: 0 });
  assert.ok(chord.voices.length >= 2);
  assert.ok(chord.voices.some((n) => n.anchor));
  assert.equal(chord.committed, false);
  {
    const map = await call('intonation', {
      revision,
      at: 0,
      to: 1920,
      unit: 240,
      track: 1,
      steps: [-8, 0, 3, 7, 11, 19],
      prime: 7,
      draft_id: morph.draft_id,
    });
    assert.equal(map.committed, false);
    assert.equal(map.draft_id, morph.draft_id);
    assert.equal(map.columns.length, 8);
    assert.equal(map.columns[0].rows.length, 6);
    assert.ok(map.columns[0].rows[0][1] >= map.columns[0].rows[1][1]);
    const harmonic = await call('intonation', { revision, at: 0, reference_step: 0, steps: [11], prime: 3 });
    const fifth = harmonic.columns[0].rows[0];
    assert.deepEqual(fifth.slice(2, 5), [0, 3, 2]);
    assert.ok(Math.abs(fifth[5] - ((1200 * 11) / 19 - 1200 * Math.log2(1.5))) < 0.00051);
  }
  const phraseDraft = await call('intonation', {
    revision,
    at: 0,
    to: 7680,
    prime: 7,
    max_cents: 10,
    strength: 0.75,
  });
  assert.ok(phraseDraft.changed > 0 && phraseDraft.pairs > 0 && phraseDraft.max_cents <= 7.500001);
  assert.ok(phraseDraft.after_rms_cents < phraseDraft.before_rms_cents);
  assert.equal(phraseDraft.committed, false);
  const topShift = phraseDraft.examples[0];
  const afterShift = await call('intonation', { revision, at: topShift.at, draft_id: phraseDraft.draft_id });
  const beforeShift = await call('intonation', { revision, at: topShift.at });
  const frequency = (review) => review.voices.find((n) => n.note === topShift.note).hz;
  assert.ok(
    Math.abs(1200 * Math.log2(frequency(afterShift) / frequency(beforeShift)) - topShift.correction_cents) <
      1e-8,
  );
  assert.equal(afterShift.draft_id, phraseDraft.draft_id);
  const phraseBranch = await call('intonation', {
    revision,
    at: 0,
    to: 3840,
    track: 1,
    anchor_track: 3,
    prime: 5,
    draft_id: phraseDraft.draft_id,
  });
  assert.ok(phraseBranch.draft_id !== phraseDraft.draft_id);
  assert.equal((await call('score', { limit: 0 })).revision, revision);
  for (const fields of [
    { to: 3840, targets: [] },
    { to: 3840, anchor_track: 1, track: 1 },
    { prime: 5 },
    { to: 960, prime: 9 },
    { steps: [0], unit: 0 },
    { steps: [0], strength: 1 },
    { reference_step: 0, anchor_track: 1, steps: [0] },
    { steps: [0, 1, 1] },
  ]) {
    assert.ok(
      (await client.callTool({ name: 'intonation', arguments: { revision, at: 0, ...fields } })).isError,
    );
  }
  if (chord.edits.length) {
    const tuned = await call('edit', { revision, edits: chord.edits, dry_run: true });
    assert.ok(tuned.dry_run);
  }
  const snap = await call('studio', { include_editor: false });
  assert.equal(snap.revision, revision);
  assert.equal(
    (await call('studio', { since: snap.cursor, wait_ms: 20, include_editor: false })).changed,
    false,
  );
  const watching = call('studio', { since: snap.cursor, wait_ms: 2500, include_editor: false });
  await new Promise((resolve) => setTimeout(resolve, 60));
  const p = await call('new_score', { revision, title: 'Проверка', edo: 31, bars: 4 });
  const changed = await watching;
  assert.ok(changed.changed, 'A pending studio request must not block edits on its own pipe');
  assert.equal(changed.revision, p.revision);
  {
    const revision = p.revision;
    const trial = await call('edit', {
      revision, dry_run: true,
      edits: [
        { op: 'settings', edo: 24, scale: [0,7,10,14,20] },
        { op: 'phrase', track: 1, at: 0, unit: 480, steps: [0, 6, 10, 14, 20, 24] },
      ],
    });
    const draft_id = trial.draft_id;
    const selection = {track: 1, ids: [1,2,3,4,5,6]};
    const suggestion = await call('tuning', {revision, draft_id, selection, five_notes: true, octave:true});
    assert.equal(suggestion.octave.revision,revision);
    assert.equal(suggestion.octave.keys[62],-17);
    assert.equal(suggestion.octave.degrees,5);
    assert.equal(suggestion.draft_id, draft_id);
    assert.equal(suggestion.five_notes.revision, revision);
    const firstSpot = suggestion.five_notes.focus;
    assert.ok([2,5].includes(firstSpot.note));
    const spot = await call('tuning', {revision, draft_id, selection:{...selection, focus_id:2}});
    assert.equal(spot.five_notes.focus.note, 2);
    assert.equal(spot.five_notes.focus.previous, 1);
    assert.equal(spot.five_notes.focus.next, 3);
    assert.equal(spot.five_notes.approach.note, 2);
    assert.ok(spot.five_notes.variations.length > 0);
    for (const v of spot.five_notes.variations) {
      assert.equal(v.changed, 1);
      assert.deepEqual(v.edits.flatMap(e => e.ids), [2]);
    }
    const invalidSpot = await client.callTool({name:'tuning', arguments:{
      revision, draft_id, selection:{...selection, focus_id:7},
    }});
    assert.equal(invalidSpot.isError, true);
    const higher = suggestion.five_notes.variations.find(v => v.id === 'lift');
    assert.deepEqual(higher.edits, [{op:'shift', track:1, ids:[2], steps:1}]);
    const other = await call('edit', {revision, draft_id, edits:higher.edits, dry_run:true});
    const voice = await call('score', {revision, draft_id:other.draft_id, ids:selection.ids});
    assert.deepEqual(voice.notes.map(n => n.note.step), [0,7,10,14,20,24]);
    const approach = suggestion.five_notes.approach;
    assert.ok(approach.arrival_ms >= 30 && approach.arrival_ms <= 100);
    assert.equal(approach.edits.length, 1);
    assert.equal(approach.edits[0].op, 'bend');
    assert.deepEqual(approach.edits[0].ids, [approach.note]);
    const curved = await call('edit', { revision, draft_id, edits: approach.edits, dry_run: true });
    const take = await call('score', { revision, draft_id: curved.draft_id, ids: selection.ids });
    assert.deepEqual(take.notes.map(n => n.note.step), [0, 6, 10, 14, 20, 24]);
    const bends = take.notes.filter(n => n.note.bend?.length);
    assert.equal(bends.length, 1);
    assert.equal(bends[0].note.id, approach.note);
    assert.equal(bends[0].note.bend[0].cents, approach.start_cents);
    assert.equal(bends[0].note.bend.at(-1).cents, 0);
    const again = await call('tuning', {
      revision, draft_id: curved.draft_id, selection: { track: 1, ids: [approach.note] },
    });
    assert.equal(again.five_notes.approach, undefined);
    const bass = await call('edit', {
      revision, draft_id, dry_run: true,
      edits: [
        { op: 'add_track', name: 'Bass', instrument: 2 },
        { op: 'phrase', track: 2, at: 0, unit: 960, steps: [-24, -20, -14], gate: 1 },
      ],
    });
    const followed = await call('tuning', {
      revision, draft_id: bass.draft_id, selection: { ...selection, bass_track: 2 },
    });
    assert.deepEqual(followed.five_notes.bass, { track: 2, covered: 6 });
    const relative = followed.five_notes.variations.find(v => v.id === 'lift');
    assert.deepEqual(relative.edits, [{op:'shift', track:1, ids:[2,3], steps:1}]);
    const moved = await call('edit', {
      revision, draft_id: bass.draft_id, edits: relative.edits, dry_run: true,
    });
    const both = await call('score', {revision, draft_id:moved.draft_id, ids:[1,2,3,4,5,6,7,8,9]});
    assert.deepEqual(both.notes.sort((a,b) => a.note.id - b.note.id).map(n => n.note.step),
      [0,7,11,14,20,24,-24,-20,-14]);
    // Both temporary scores contain new tracks. A comparison against
    // the live, empty sheet would misreport all nine notes as additions.
    const ab = { revision, compare_to: bass.draft_id, draft_id: moved.draft_id, from: 0, to: 2880 };
    const map = await call('piano_roll', ab);
    assert.equal(map.compare_to, ab.compare_to);
    assert.equal(map.changes_in_project.modified, 2);
    assert.equal(map.changes_in_project.added, 0);
    const pair = await client.callTool({ name: 'preview', arguments: ab });
    assert.equal(pair.isError, false);
    const { comparison, committed } = pair.structuredContent;
    assert.equal(committed, false);
    assert.equal(pair.structuredContent.compare_to, ab.compare_to);
    assert.equal(pair.structuredContent.draft_id, ab.draft_id);
    assert.equal(comparison.rate, 24000);
    assert.equal(comparison.a.levels.rate, 48000);
    assert.equal(comparison.b.start_frame, comparison.a.frames + 2400);
    assert.equal(comparison.a.frames, comparison.b.frames);
    assert.equal(pair.content[1].mimeType, 'audio/wav');
    const pcm = Buffer.from(pair.content[1].data, 'base64').subarray(44);
    const start = 2 * comparison.b.start_frame;
    assert.equal(pcm.length, start + 2 * comparison.b.frames);
    assert.ok(pcm.subarray(0, 4800).equals(pcm.subarray(start, start + 4800)));
    assert.ok(!pcm.subarray(0, comparison.a.frames * 2).equals(pcm.subarray(start)));
    const missing = await client.callTool({
      name: 'preview', arguments: { ...ab, compare_to: draft_id, track: 2 },
    });
    assert.ok(missing.isError);
    assert.match(missing.content[0].text, /track present in both|дорожку из обеих/);
    console.log('MCP A/B · parent and child drafts, exact audio boundary, two changed notes, unchanged bass');
    for (const bass_track of [1,3]) {
      const bad = await client.callTool({name:'tuning',arguments:{
        revision,draft_id:bass.draft_id,selection:{...selection,bass_track},
      }});
      assert.ok(bad.isError);
    }
    for (const bad of [{edo:12},{revision:revision+1},{selection:{track:1,ids:[1,1]}}]) {
      const res = await client.callTool({name:'tuning', arguments:{revision,draft_id,selection,...bad}});
      assert.ok(res.isError);
    }
    assert.equal((await call('score', {revision})).matching_notes, 0);
    console.log('MCP phrase variations · draft shifts and bends, existing expression protected, stale selection rejected');
    const pattern = { track: 1, at: 3840, unit: 240, keys: 'Z X:2 . Z,V@83' };
    const query = await call('tuning', { revision, draft_id, pattern });
    const branches = [];
    for (const choice of query.five_notes.choices.slice(0, 2)) {
      const branch = await call('edit', { revision, draft_id, edits: choice.edits, dry_run: true });
      const line = await call('score', { revision, draft_id: branch.draft_id, from: 3840 });
      const notes = line.notes.map(({ note }) => [note.step, note.start, note.duration, note.velocity]);
      assert.deepEqual(notes, [
        [0,3840,216,104], [choice.id === 'minor' ? 6 : 7,4080,432,104],
        [0,4800,216,83], [14,4800,216,83],
      ]);
      branches.push(branch.draft_id);
    }
    const patternAB = { revision, compare_to: branches[0], draft_id: branches[1], from: 3840, to: 5040 };
    const changes = (await call('piano_roll', patternAB)).changes_in_project;
    assert.equal(changes.added, 0);
    assert.equal(changes.modified, 1);
    const listen = await client.callTool({ name: 'preview', arguments: patternAB });
    assert.equal(listen.isError, false);
    const frames = listen.structuredContent.comparison;
    assert.equal(frames.a.frames, frames.b.frames);
    const raw = Buffer.from(listen.content[1].data, 'base64').subarray(44);
    assert.ok(!raw.subarray(0, 2 * frames.a.frames).equals(raw.subarray(2 * frames.b.start_frame)));
    assert.equal((await call('score', { revision })).matching_notes, 0);
    console.log('MCP Five notes · keyboard pattern, chord, rest, accent and A/B of sibling drafts');
    const repeated = await call('edit', {
      revision, dry_run: true,
      edits: [
        { op: 'settings', edo: 24 },
        { op: 'phrase', track: 1, at: 0, unit: 240, steps: [0, 0, 0] },
      ],
    });
    const base = { revision, draft_id: repeated.draft_id };
    const repeats = await call('tuning', { ...base, selection: { track: 1, ids: [3, 1, 2] } });
    const neighbor = repeats.five_notes.neighbor;
    assert.equal(neighbor.note, 2);
    assert.equal(neighbor.cents, 50);
    const touch = await call('edit', { ...base, dry_run: true, edits: neighbor.edits });
    const shifted = await call('score', { revision, draft_id: touch.draft_id });
    assert.deepEqual(shifted.notes.map(({ note }) => note.step), [0, 1, 0]);
    const reply = { op: 'repeat', track: 1, ids: [3, 1, 2], at: 960, choice: 'neighbor', focus_id: 2 };
    const pairDraft = await call('edit', { ...base, dry_run: true, edits: [reply] });
    const pairBase = { revision, draft_id: pairDraft.draft_id };
    const answer = await call('score', pairBase);
    assert.deepEqual(answer.notes.map(({ note }) => [note.step, note.start]), [
      [0, 0], [0, 240], [0, 480], [0, 960], [1, 1200], [0, 1440],
    ]);
    const delta = await call('piano_roll', { ...pairBase, compare_to: base.draft_id });
    assert.equal(delta.changes_in_project.added, 3);
    assert.equal(delta.changes_in_project.modified, 0);
    const busy = await client.callTool({ name: 'edit', arguments: { ...pairBase, dry_run: true, edits: [reply] } });
    assert.equal(busy.isError, true);
    assert.deepEqual(await call('score', pairBase), answer);
    console.log('MCP repeat · independent copy in a child draft, occupied range rejected');
    const request = { ...base, selection: { track: 1, ids: [3] }, next_unit: 480 };
    for (const bad of [{ revision: undefined }, { revision: revision + 1 }, { selection: undefined },
      { next_unit: 0 }, { tonic: 1 }, { selection: { track: 1, ids: [1] } }]) {
      assert.equal((await client.callTool({ name: 'tuning', arguments: { ...request, ...bad } })).isError, true);
    }
    const { next } = (await call('tuning', request)).five_notes;
    assert.deepEqual(next.context, [1, 2, 3]);
    assert.equal(next.at, 720);
    const color = next.choices.find(c => c.id === 'color');
    assert.equal(color.cents, 150);
    const more = await call('edit', { ...base, dry_run: true, edits: color.edits });
    const melody = await call('score', { revision, draft_id: more.draft_id });
    assert.deepEqual(melody.notes.map(({ note }) => [note.step, note.start]), [
      [0, 0], [0, 240], [0, 480], [3, 720],
    ]);
    assert.equal((await call('score', base)).matching_notes, 3);
    console.log('MCP next note · draft pulse and color, stale or incomplete requests rejected');
    const withArrival = await call('edit', { ...base, dry_run: true, edits: [
      { op: 'write', track: 1, notes: [{ step: 2, start: 960, duration: 180 }] },
    ] });
    const gap = { ...base, draft_id: withArrival.draft_id };
    const bridge = (await call('tuning', { ...request, ...gap })).five_notes.next;
    assert.equal(bridge.arrival, 4);
    const [passing] = bridge.choices;
    assert.equal(passing.id, 'between');
    assert.deepEqual([passing.cents, passing.to_arrival], [50, 50]);
    const connected = await call('edit', { ...gap, dry_run: true, edits: passing.edits });
    const gapScore = await call('score', { revision, draft_id: connected.draft_id });
    assert.deepEqual(gapScore.notes.slice(-3).map(({ note }) => [note.step, note.start, note.id]), [
      [0, 480, 3], [1, 720, 5], [2, 960, 4],
    ]);
    assert.equal((await call('score', gap)).matching_notes, 4);
    console.log('MCP between · 50 cents into and out of a gap, arrival unchanged');
    assert.deepEqual((await call('score', base)).notes.map(({ note }) => note.step), [0, 0, 0]);
    assert.equal((await call('score', { revision })).matching_notes, 0);
    console.log('MCP neighbor tone · one quarter tone, original draft and score unchanged');
  }
  const edits = [
    { op: 'phrase', track: 1, at: 0, unit: 480, steps: [0, 5, null, 9, 10, 8, 5, 0] },
    {
      op: 'automation',
      track: 1,
      lane: 'expression',
      points: [
        { tick: 0, value: 0.2 },
        { tick: 3840, value: 1 },
      ],
    },
  ];
  const dry = await call('edit', { revision: p.revision, edits, dry_run: true, diagnose: true });
  assert.equal(dry.analysis.notes, 7);
  assert.equal(dry.matching_notes, 7);
  assert.equal(dry.committed, false);
  assert.equal(dry.draft_id.length, 32);
  const draft = { revision: p.revision, draft_id: dry.draft_id };
  const motives = await call('motif', { ...draft, motif: { track: 1, pin: [1, 7], seed: 15, at: 3840 } });
  assert.equal(motives.committed, false);
  assert.equal(motives.draft_id, dry.draft_id);
  assert.equal(motives.variants.length, 3);
  const coloration = motives.variants.find((v) => v.style === 'color');
  assert.equal(coloration.steps[0], 0);
  assert.equal(coloration.steps[6], 0);
  const continuation = await call('edit', { ...draft, dry_run: true, edits: coloration.edits });
  assert.equal(continuation.matching_notes, 14);
  const response = await call('score', { draft_id: continuation.draft_id, from: 3840 });
  assert.deepEqual(
    response.notes.map((n) => n.note.step),
    coloration.steps,
  );
  const timing = await call('edit', {
    ...draft,
    dry_run: true,
    edits: [
      {
        op: 'tempo',
        points: [
          { tick: 0, bpm: 120 },
          { tick: 960, bpm: 60 },
        ],
      },
      { op: 'tempo_ramp', from: 1920, to: 3840, end_bpm: 140, every: 240 },
    ],
  });
  const tempi = await call('tempo', {
    revision: p.revision,
    draft_id: timing.draft_id,
    ticks: [0, 960, 1920, 3840],
    seconds: [0, 0.5, 1.5],
    limit: 2,
  });
  assert.equal(tempi.ticks[2].seconds, 1.5);
  assert.equal(tempi.seconds[1].tick, 960);
  assert.equal(tempi.ticks[3].bpm, 140);
  assert.equal(tempi.next_offset, 2);
  assert.equal((await call('tempo', draft)).changes.length, 0);
  assert.equal((await call('tempo', {})).changes.length, 0);
  const scaleData = await call('tuning', { edo: 31, scl: 'Ratios\n5\n9/8\n5/4\n3/2\n7/4\n2/1' });
  const projected = scaleData.scala.fit;
  assert.deepEqual(projected.steps, [0, 5, 10, 18, 25]);
  const withScale = await call('edit', { ...draft, dry_run: true, edits: [projected.settings] });
  assert.deepEqual(withScale.scale, projected.steps);
  assert.equal((await call('analyze', draft)).notes, 7);
  assert.equal((await call('score', draft)).matching_notes, 7);
  const drawing = await client.callTool({ name: 'piano_roll', arguments: draft });
  assert.equal(drawing.content[1].type, 'image');
  assert.equal(drawing.content[1].mimeType, 'image/png');
  assert.equal(drawing.structuredContent.changes_in_project.added, 7);
  assert.equal(Buffer.from(drawing.content[1].data, 'base64').subarray(1, 4).toString(), 'PNG');
  assert.equal((await call('score')).matching_notes, 0);
  const take = await client.callTool({
    name: 'preview',
    arguments: { ...draft, to: 3840 },
  });
  assert.equal(take.content[1].type, 'audio');
  const measured = await call('levels', { ...draft, to: 3840 });
  const { timeline, ...stats } = measured.levels;
  assert.deepEqual(take.structuredContent.levels, stats);
  assert.ok(timeline.peak_dbfs.length > 0 && timeline.peak_dbfs.length <= 48);
  assert.ok(stats.integrated_lufs < 0 && stats.true_peak_dbtp >= stats.peak_dbfs);
  assert.ok(Math.abs(stats.frames / 48000 - measured.seconds_with_tail) < 1e-8);
  const empty = await call('levels', { revision: p.revision, to: 3840 });
  assert.equal(empty.levels.integrated_lufs, null);
  assert.equal(empty.levels.true_peak_dbtp, null);
  const wav = Buffer.from(take.content[1].data, 'base64');
  assert.equal(wav.toString('ascii', 0, 4), 'RIFF');
  const direct = await client.callTool({
    name: 'preview',
    arguments: { revision: p.revision, edits, to: 3840 },
  });
  assert.equal(direct.content[1].data === take.content[1].data, true);
  const yes = await call('edit', draft);
  assert.ok(
    (await client.callTool({ name: 'edit', arguments: { ...draft, revision: yes.revision } })).isError,
  );
  const dynamics = await call('automation', {
    revision: yes.revision,
    track: 1,
    lane: 'expression',
    from: 1920,
  });
  assert.ok(Math.abs(dynamics.value_from - 0.6) < 1e-8);
  assert.equal(dynamics.points[0].tick, 3840);
  const second = await call('counterline', {
    revision: yes.revision,
    melody: { track: 1, palette: 'neutral', exact: true },
  });
  assert.equal(second.committed, false);
  assert.ok(second.variants.length >= 2);
  const pair = { revision: yes.revision, edits: second.variants[0].edits };
  assert.equal((await call('edit', { ...pair, dry_run: true })).matching_notes, 14);
  assert.equal((await call('piano_roll', pair)).changes_in_project.added, 7);
  assert.equal((await call('score')).matching_notes, 7);
  const compact = await call('score', { compact: true, revision: yes.revision, limit: 2 });
  assert.equal(compact.next_offset, 2);
  assert.deepEqual(compact.notes[0].slice(0, 3), [1, 1, 0]);
  assert.equal(compact.note_columns[6], 'fine');
  const picked = await call('score', { revision: yes.revision, ids: [1, 3, 7], offset: 1, limit: 2 });
  assert.deepEqual(
    picked.notes.map((n) => n.note.id),
    [3, 7],
  );
  assert.equal((await call('analyze', { ids: [1, 3, 7] })).notes, 3);
  assert.equal((await call('score', { ids: [] })).matching_notes, 0);
  assert.ok(
    (await client.callTool({ name: 'score', arguments: { revision: p.revision, offset: 2 } })).isError,
  );
  const gesture = {
    pressure: [
      { at: 0, value: 0 },
      { at: 0.65, value: 122 },
    ],
    slide: [
      { at: 0, value: 18 },
      { at: 1, value: 98 },
    ],
  };
  const touched = await call('edit', {
    revision: yes.revision,
    dry_run: true,
    edits: [{ op: 'modulate', track: 1, ids: [1], ...gesture }],
  });
  const expression = { revision: yes.revision, draft_id: touched.draft_id };
  const withTouch = await call('score', { ...expression, compact: true });
  assert.deepEqual(withTouch.modulation_by_id, { 1: gesture });
  assert.equal((await call('piano_roll', expression)).changes_in_project.modified, 1);
  const gestureStats = await call('analyze', expression);
  assert.deepEqual(gestureStats.slide_range, [18, 98]);
  assert.equal(gestureStats.pressure_peak, 122);
  assert.equal(gestureStats.modulated_notes, 1);
  assert.equal(withTouch.tracks[0].modulated_notes, 1);
  const audition = await client.callTool({ name: 'preview', arguments: { ...expression, to: 3840 } });
  assert.equal(audition.content[1].type, 'audio');
  assert.equal(audition.content[1].data === take.content[1].data, false);
  assert.equal((await call('score', { compact: true })).modulation_by_id, undefined);
  // The drawing and all seven expression lanes share one session draft.
  const pictureDraft = await call('edit', {
    revision: yes.revision, dry_run: true,
    edits: [
      { op: 'stroke', track: 1, points: [[0, 0.125], [160, 53.75], [480, 98.5]] },
      { op: 'depth', track: 1, ids: [8], axis: 'level', points: [[0, 127], [240, 40], [480, 0]] },
      { op: 'depth', track: 1, ids: [8], axis: 'low', points: [[0, 64], [480, 101.5]] },
    ],
  });
  const brush = {revision:yes.revision, draft_id:pictureDraft.draft_id, track:1, from:120, to:360};
  const z = await call('piano_roll', {...brush, axis:'level'});
  assert.equal(z.depth.neutral,127);
  assert.deepEqual(z.depth.curves,[{track:1,id:8,points:[[120,83.5],[240,40],[360,20]]}]);
  assert.equal(z.depth.curves_in_view,1);
  const withoutZ = await call('piano_roll',brush);
  assert.equal(withoutZ.depth,undefined);
  assert.equal(z.axes.height,withoutZ.axes.height+160);
  assert.equal((await call('piano_roll',{...brush,axis:'low'})).depth.neutral,64);
  assert.ok((await client.callTool({name:'piano_roll',arguments:{...brush,axis:'invalid'}})).isError);
  assert.equal((await client.callTool({name:'preview',arguments:brush})).content[1].type,'audio');
  assert.equal((await call('score')).matching_notes,7);
  const arranged = await call('edit', {
    revision: yes.revision,
    edits: [
      { op: 'section', action: 'copy', first: 1, bars: 1 },
      { op: 'marker', bar: 2, name: 'Ответ' },
    ],
    dry_run: true,
  });
  assert.equal(arranged.bars, 5);
  assert.equal(arranged.matching_notes, 14);
  assert.equal(arranged.markers[0].name, 'Ответ');
  const shaped = {
    revision: yes.revision,
    edits: [{ op: 'shape', track: 1, dynamics: [-9, 11, -5], timing: 16, legato: true, gate: 0.93, seed: 3 }],
  };
  assert.ok((await call('edit', { ...shaped, dry_run: true })).dry_run);
  const shapedRoll = await call('piano_roll', shaped);
  assert.equal(shapedRoll.changes_in_project.modified, 7);
  assert.equal((await call('score')).matching_notes, 7);
  assert.ok((await client.callTool({ name: 'edit', arguments: { revision: p.revision, edits } })).isError);
  assert.equal((await call('analyze')).notes, 7);
  assert.equal((await call('tuning')).edo, 31);
  const layout = (await call('tuning', { keyboard: { mode: 'fifth' } })).keyboard;
  assert.equal(layout.steps.length, 40);
  assert.equal(layout.steps[10] - layout.steps[0], 18);
  assert.equal(layout.interval, '3/2');
  assert.equal((await call('instruments')).total, 1024);
  assert.equal((await call('instruments', { source: 'synth' })).total, 1000);
  assert.equal((await call('instruments', { source: 'acoustic' })).total, 24);
  const harp = await call('instruments', { id: 1005 });
  assert.ok(harp.voice.registers.length >= 8);
  assert.ok(harp.voice.registers[0].root_hz < 50);
  assert.equal(harp.voice.registers[0].looped, false);
  const similar = await call('instruments', { like: 1005, limit: 8 });
  assert.equal(similar.instruments[0].id, 1005);
  assert.equal(similar.instruments[0].factory_metrics.distance, 0);
  assert.ok(similar.instruments[1].factory_metrics.distance > 0);
  const rightRegister = await call('instruments', {
    track: 1,
    revision: yes.revision,
    from: 0,
    to: 3840,
    order: 'bright',
    source: 'acoustic',
  });
  assert.ok(rightRegister.listening_tests.notes > 0);
  assert.equal(rightRegister.total, 24);
  assert.ok(
    rightRegister.instruments[0].factory_metrics.centroid_ratio >
      rightRegister.instruments.at(-1).factory_metrics.centroid_ratio,
  );
  const candidateVoice = await call('edit', {
    revision: yes.revision,
    dry_run: true,
    edits: [{ op: 'track', track: 1, instrument: 1005 }],
  });
  const candidateTimbres = await call('instruments', {
    track: 1,
    revision: yes.revision,
    draft_id: candidateVoice.draft_id,
  });
  assert.equal(candidateTimbres.listening_tests.notes, 7);
  assert.equal(candidateTimbres.instruments[0].id, 1005);
  assert.equal(candidateTimbres.instruments[0].factory_metrics.distance, 0);
  for (const args of [
    { track: 1 },
    { order: 'contrast' },
    { like: 0 },
    { track: 1, revision: p.revision },
    { to: 960 },
  ]) {
    assert.ok((await client.callTool({ name: 'instruments', arguments: args })).isError);
  }
  const acousticPreview = await client.callTool({
    name: 'preview',
    arguments: { revision: yes.revision, to: 3840, edits: [{ op: 'track', track: 1, instrument: 1005 }] },
  });
  assert.equal(acousticPreview.content[1]?.type, 'audio');
  assert.notEqual(acousticPreview.content[1].data, take.content[1].data);
  assert.equal((await call('score')).revision, yes.revision);
  const voice = await call('instruments', { id: 392, tone: { vibrato: 0, width: 0 } });
  assert.equal(voice.voice.vibrato_cents, 0);
  assert.equal(voice.voice.held_partials.length, 16);
  assert.equal(voice.voice.partial_tuning.percent, 0);
  assert.equal(voice.voice.partial_tuning.edo, 31);
  const tunedVoice = { id: 601, track: 1, revision: yes.revision, tone: { partial_tuning: 100 } };
  const alternative = await call('edit', {
    revision: yes.revision,
    dry_run: true,
    edits: [
      { op: 'settings', edo: 13 },
      { op: 'track', track: 1, instrument: 601, tone: tunedVoice.tone },
    ],
  });
  const gridVoice = (await call('instruments', { ...tunedVoice, draft_id: alternative.draft_id })).voice
    .partial_tuning;
  assert.equal(gridVoice.edo, 13);
  assert.equal(gridVoice.percent, 100);
  assert.equal(gridVoice.partials[2][0], 21);
  assert.ok(Math.abs(gridVoice.partials[2][2] * 220 - 674.0652) < 0.0001);
  assert.equal((await call('instruments', tunedVoice)).voice.partial_tuning.edo, 31);
  assert.ok(
    (await client.callTool({ name: 'instruments', arguments: { id: 601, tone: { partial_tuning: 101 } } }))
      .isError,
  );
  const custom = await call('piano_roll', {
    revision: yes.revision,
    edits: [{ op: 'track', track: 1, tone: { pure: true } }],
  });
  assert.equal(custom.changes_in_project.tracks[0].patch, true);
  await call('checkpoint', { revision: yes.revision, name: 'first' });
  const { directory } = await call('sound_inbox');
  assert.equal((await call('sound_brief', { track: 1 })).root_hz_hint, 440);
  const phraseBrief = await call('sound_brief', { track: 1, target: 'melody', from: 0, to: 3840 });
  assert.equal(phraseBrief.target, 'melody');
  assert.match(phraseBrief.request.caption.description, /monophonic/);
  assert.equal(phraseBrief.request.seconds, 2.1);
  const receive = { file: 'test', wav_base64: wav.toString('base64') };
  const incoming = await call('sound_receive', receive);
  assert.equal(incoming.received, true);
  assert.equal(incoming.committed, false);
  assert.equal(incoming.sample_rate, 48000);
  assert.ok((await stat(join(directory, 'test.wav'))).size > 44);
  for (const args of [
    receive,
    { ...receive, file: '../outside' },
    { file: 'invalid', wav_base64: 'AAAA' },
    { file: 'no', wav_base64: 'unavailable' },
  ]) {
    assert.ok((await client.callTool({ name: 'sound_receive', arguments: args })).isError);
  }
  assert.deepEqual((await call('sound_inbox')).wav_stems, ['test']);
  const regs = await call('sound_brief', { track: 1, target: 'registers' });
  assert.deepEqual(regs.register_hz_hints, [110, 220, 440, 880, 1760]);
  assert.equal(regs.request.seconds, 15);
  assert.equal(
    (await call('sound_receive', { file: 'reed', wav_base64: qaTones().toString('base64') })).received,
    true,
  );
  const { scan } = await call('sound_inbox', { scan: 'reed', gap_ms: 100 });
  assert.equal(scan.detected, 5);
  assert.deepEqual(scan.check_indices, []);
  assert.ok(
    scan.slices.every(
      ([a, b, hz], i) => b > a && Math.abs(1200 * Math.log2(hz / regs.register_hz_hints[i])) < 1,
    ),
  );
  const reed = { file: 'reed', name: 'Тростник', track: 1, slices: scan.slices, looped: true };
  const reedPreview = { revision: yes.revision, wav: reed, step: 31 };
  const keyTest = await client.callTool({ name: 'sound_preview', arguments: reedPreview });
  assert.equal(keyTest.content[1].type, 'audio');
  assert.equal(keyTest.structuredContent.test_tone_hz, 880);
  assert.equal(keyTest.structuredContent.register_count, 5);
  assert.equal((await call('score')).tracks[0].sample, null);
  for (const bad of [
    { root_hz: 110 },
    { zones: [{ file: 'reed' }] },
    {
      slices: [
        [6000, 9500, 220],
        [9400, 12000, 330],
      ],
    },
  ]) {
    assert.ok(
      (
        await client.callTool({
          name: 'sound_preview',
          arguments: { ...reedPreview, wav: { ...reed, ...bad } },
        })
      ).isError,
    );
  }
  const transcription = await call('sound_transcribe', {
    revision: yes.revision,
    file: 'test',
    options: { mode: 'pitch' },
  });
  assert.ok(transcription.notes >= 2);
  assert.equal(transcription.committed, false);
  assert.equal((await call('score')).tracks.length, 1);
  const transcribed = await call('edit', {
    revision: yes.revision,
    edits: transcription.edits,
    dry_run: true,
  });
  assert.equal(transcribed.tracks.length, 2);
  assert.equal(transcribed.tracks[1].notes, transcription.notes);
  const sound = {
    file: 'test',
    track: 1,
    root_hz: 440,
    zones: [{ file: 'test', root_hz: 220, looped: true }],
  };
  const heard = await client.callTool({
    name: 'sound_preview',
    arguments: { revision: yes.revision, wav: sound },
  });
  assert.equal(heard.content[1].type, 'audio');
  assert.equal(heard.structuredContent.committed, false);
  assert.equal(heard.structuredContent.register_count, 2);
  const convo = await call('collaboration');
  const proposed = await call('propose', {
    revision: yes.revision,
    review_id: convo.review.id,
    takes: [
      { name: 'A', description: 'Incoming WAV', wav: sound },
      { name: 'B', description: 'Five registers', wav: reed },
    ],
  });
  assert.equal(proposed.takes[0].wav.root_hz, 440);
  assert.equal(proposed.takes[1].wav.register_count, 5);
  const view = { revision: yes.revision, review_id: proposed.id, take_index: 0 };
  const viewWav = await call('piano_roll', view);
  assert.ok(viewWav.changes_in_project.tracks[0].patch);
  assert.equal((await client.callTool({ name: 'preview', arguments: view })).content[1].type, 'audio');
  assert.ok((await client.callTool({ name: 'piano_roll', arguments: { ...view, edits } })).isError);
  assert.equal((await call('score')).tracks[0].sample, null);
  const imp = await call('sound_import', { ...sound, revision: yes.revision });
  assert.equal((await call('score')).tracks[0].sample.recordings.length, 2);
  await call('checkpoint', { revision: imp.revision, name: 'sampled' });
  const restored = await call('restore', { revision: imp.revision, name: 'first' });
  assert.deepEqual((await call('versions')).names.sort(), ['first', 'sampled']);
  const snapshotRef = { revision: restored.revision, name: 'sampled' };
  const historic = await call('versions', snapshotRef);
  assert.equal(historic.committed, false);
  assert.equal(historic.tracks[0].sample.recordings.length, 2);
  assert.equal((await call('score')).tracks[0].sample, null);
  const passage = await call('versions', { ...snapshotRef, track: 1, from: 120, to: 900, at: 4000 });
  assert.equal(passage.part.at, 4000);
  assert.equal(passage.part.end, 4780);
  assert.ok(passage.part.clipped >= 1);
  assert.equal(passage.tracks.at(-1).sample.recordings.length, 2);
  const borrowed = { revision: restored.revision, draft_id: passage.draft_id, track: passage.part.track };
  const portion = await call('score', borrowed);
  assert.equal(portion.notes[0].note.start, 4000);
  assert.equal(
    (await client.callTool({ name: 'preview', arguments: { ...borrowed, from: 4000, to: 4780 } })).content[1]
      .type,
    'audio',
  );
  for (const bad of [
    { name: 'sampled' },
    { ...snapshotRef, name: '../first' },
    { ...snapshotRef, revision: imp.revision },
    { ...snapshotRef, from: 0 },
    { ...snapshotRef, track: 77 },
  ]) {
    assert.ok((await client.callTool({ name: 'versions', arguments: bad })).isError);
  }
  assert.equal((await call('score')).revision, restored.revision);
  const after = await call('undo', { revision: restored.revision });
  let master;
  for (const format of ['wav', 'scl', 'kbm', 'tun', 'mid', 'lada']) {
    const file = await call('export', { name: 'take', revision: after.revision, format });
    assert.ok((await stat(file.path)).size > 40);
    if (format === 'wav') master = await readFile(file.path);
    if (format === 'tun') {
      assert.match(file.path, /take\.tun$/);
      assert.match(await readFile(file.path, 'ascii'), /C to C keyboard[\s\S]*\[Exact Tuning\]/);
    }
  }
  for (const variant of [{ track: 1 }, { from: 0 }, { to: 960 }, { cycle: true }]) {
    const args = { name: 'invalid_tun', revision: after.revision, format: 'tun', ...variant };
    assert.ok((await client.callTool({ name: 'export', arguments: args })).isError);
  }
  const normal = {
    name: 'levelled',
    revision: after.revision,
    format: 'wav',
    to: 3840,
    master: { lufs: -16, peak: -1.5, limit_db: 3 },
  };
  for (const invalid of [
    { format: 'mid' },
    { master: { lufs: -14, peak: 0 } },
    { master: { lufs: -20, peak: -1, limit_db: 8 } },
  ]) {
    assert.ok((await client.callTool({ name: 'export', arguments: { ...normal, ...invalid } })).isError);
  }
  const leveled = await call('export', normal);
  assert.ok(leveled.master.output.true_peak_dbtp <= -1.5);
  assert.ok(leveled.master.reduction_db <= 3);
  assert.equal(leveled.master.output.frames * 6 + 44, leveled.bytes);
  assert.equal(
    leveled.master.input.integrated_lufs,
    (await call('levels', { revision: after.revision, to: 3840 })).levels.integrated_lufs,
  );
  assert.ok((await client.callTool({ name: 'export', arguments: normal })).isError);
  const looped = await call('export', { ...normal, name: 'loop1', cycle: true });
  assert.equal(looped.master.output.frames, leveled.master.output.frames - 144000);
  assert.ok(looped.master.output.true_peak_dbtp <= -1.5);
  const rawCycle = await call('export', {
    name: 'loop2',
    revision: after.revision,
    format: 'wav',
    cycle: true,
    to: 3840,
  });
  assert.equal(rawCycle.bytes, looped.bytes);
  assert.ok(
    (
      await client.callTool({
        name: 'export',
        arguments: { name: 'loopInvalid', revision: after.revision, format: 'mid', cycle: true },
      })
    ).isError,
  );
  const loopFromFile = await call('export', {
    name: 'loop3',
    revision: after.revision,
    format: 'wav',
    cycle: true,
  });
  const loopViaCli = join(dir, 'loop-cli.wav');
  execFileSync(resolve(process.argv[2] || 'target/debug/edo'), [
    '--workspace',
    dir,
    'export',
    loopViaCli,
    '--loop',
  ]);
  assert.ok((await readFile(loopFromFile.path)).equals(await readFile(loopViaCli)));
  // Generate an authorized >5 MiB input from our own test render. Read an
  // independent mix over the same stdio connection while it is being sent.
  const transfer = (action, options = {}) => call('sound_transfer', { action, ...options });
  const long = Buffer.concat([master, master.subarray(44), master.subarray(44)]);
  long.writeUInt32LE(long.length - 8, 4);
  long.writeUInt32LE(long.length - 44, 40);
  assert.ok(long.length > 5 * 1024 * 1024);
  const [send, receiveMix] = await Promise.all([
    transfer('begin', { file: 'duet', total_bytes: long.length }),
    transfer('render', { revision: after.revision }),
  ]);
  assert.equal(receiveMix.total_bytes, master.length);
  assert.equal(receiveMix.channels, 2);
  assert.equal(receiveMix.bits, 24);
  const status = await transfer('status');
  assert.equal(status.incoming.id, send.id);
  assert.equal(status.outgoing.id, receiveMix.id);
  const pulled = [];
  let up = 0,
    down = 0;
  while (up < long.length || down < master.length) {
    const jobs = [];
    if (up < long.length) {
      const block = long.subarray(up, up + 236513);
      jobs.push(
        transfer('push', { id: send.id, offset: up, chunk_base64: block.toString('base64') }).then((info) => {
          assert.equal(info.next_offset, up + block.length);
          up = info.next_offset;
        }),
      );
    }
    if (down < master.length) {
      jobs.push(
        transfer('read', { id: receiveMix.id, offset: down, count: 78839 }).then((info) => {
          const block = Buffer.from(info.chunk_base64, 'base64');
          assert.equal(info.offset, down);
          assert.equal(info.next_offset, down + block.length);
          assert.equal(info.complete, info.next_offset === master.length);
          pulled.push(block);
          down = info.next_offset;
        }),
      );
    }
    await Promise.all(jobs);
  }
  assert.ok(Buffer.concat(pulled).equals(master));
  assert.ok(!(await call('sound_inbox')).wav_stems.includes('duet'));
  const done = await transfer('finish', { id: send.id });
  assert.ok(done.received && !done.committed);
  assert.ok((await call('sound_inbox')).wav_stems.includes('duet'));
  await transfer('close', { id: receiveMix.id });
  assert.equal((await transfer('status')).outgoing, null);
  assert.equal((await call('score')).revision, after.revision);
  console.log(`Duplex: ${up} bytes in, ${down} bytes out, byte-identical to WAV export`);
  const stems = await call('export', { name: 'tracks', revision: after.revision, format: 'stems', to: 3840 });
  const parallel = await call('export', { name: 'score', revision: after.revision, format: 'mid1' });
  assert.equal((await readFile(parallel.path)).readUInt16BE(8), 1);
  const parts = await call('export', { name: 'parts', revision: after.revision, format: 'midstems' });
  const mpe = await call('export', { name: 'expressive', revision: after.revision, format: 'mpe', track: 1 });
  assert.equal(mpe.files.length, 1);
  assert.equal((await readFile(mpe.files[0])).subarray(0, 4).toString(), 'MThd');
  const mapped = await call('export', {
    name: 'micro',
    revision: after.revision,
    format: 'scala',
    track: 1,
    to: 3840,
  });
  const map = JSON.parse(
    await readFile(
      mapped.files.find((f) => f.endsWith('mapping.json')),
      'utf8',
    ),
  );
  assert.equal(map.to, 3840);
  assert.equal(map.maps[0].parts[0].track, 1);
  assert.ok(mapped.files.some((f) => f.endsWith(map.maps[0].kbm)));
  assert.ok(mapped.files.some((f) => f.endsWith(map.maps[0].tun)));
  assert.ok(mapped.files.some((f) => f.endsWith(map.maps[0].scl)));
  assert.ok(mapped.files.some((f) => f.endsWith(map.maps[0].parts[0].file)));
  assert.equal(parts.files.length, 1);
  assert.equal((await readFile(parts.files[0])).readUInt16BE(8), 0);
  assert.equal(stems.files.length, 1);
  assert.ok((await stat(stems.files[0])).size > 44);
  assert.equal((await call('transport', { action: 'stop', revision: after.revision })).acknowledged, false);
  await riftMcp(Client, StdioClientTransport, resolve(process.argv[2] || 'target/debug/edo'), join(dir,'Rift MCP'));
  await waveMcp(Client, StdioClientTransport, resolve(process.argv[2] || 'target/debug/edo'), join(dir, 'Wave MCP'));
  const reviewer = new Client({ name: 'Lada QA • Review', version: '1' }, { capabilities: {} });
  try {
    await reviewer.connect(
      new StdioClientTransport({
        command: resolve(process.argv[2] || 'target/debug/edo'),
        args: ['mcp', '--review-only', '--workspace', join(dir, 'Режим вариантов')],
      }),
    );
    const ask = (name, args = {}) => reviewer.callTool({ name, arguments: args });
    const advertised = (await reviewer.listTools()).tools;
    assert.equal(advertised.length, 24);
    const reviewEdit = advertised.find((t) => t.name === 'edit');
    assert.ok(reviewEdit.inputSchema.required.includes('dry_run'));
    assert.equal(reviewEdit.inputSchema.properties.dry_run.const, true);
    assert.ok(reviewEdit.annotations.readOnlyHint && !reviewEdit.annotations.destructiveHint);
    const before = (await ask('score')).structuredContent;
    const reviewArgs = { revision: before.revision, edits: [{ op: 'settings', title: 'Только пример' }] };
    const proposedDraft = (await ask('edit', { ...reviewArgs, dry_run: true })).structuredContent;
    assert.ok(proposedDraft.draft_id);
    const draft_id = proposedDraft.draft_id;
    const sample = await ask('preview', { revision: before.revision, draft_id, to: 960 });
    assert.equal(sample.content[1]?.type, 'audio');
    const info = await reviewer.readResource({ uri: 'lada://guide/editing' });
    assert.match(info.contents[0].text, /Review-only/);
    for (const t of ['new_score', 'checkpoint', 'undo', 'restore', 'export', 'transport', 'sound_import']) {
      assert.ok(!advertised.some((e) => e.name === t));
      const failed = await ask(t, { revision: before.revision, format: 'wav', name: 'test' });
      assert.ok(failed.isError);
      assert.match(failed.content[0].text, /Review-only/);
    }
    for (const args of [
      reviewArgs,
      { ...reviewArgs, dry_run: false },
      { revision: before.revision, draft_id },
    ]) {
      const failed = await ask('edit', args);
      assert.ok(failed.isError);
      assert.match(failed.content[0].text, /dry_run=true/);
    }
    const variant = await ask('propose', {
      revision: before.revision,
      review_id: '',
      takes: [{ name: 'Вариант', description: 'Новый заголовок', draft_id }],
    });
    assert.equal(variant.isError, false, variant.content[0].text);
    assert.equal((await ask('collaboration')).structuredContent.review.status, 'proposed');
    assert.deepEqual((await ask('versions')).structuredContent.names, []);
    await copyFile(
      join(dir, 'versions', 'sampled.lada'),
      join(dir, 'Режим вариантов', 'versions', 'sampled.lada'),
    );
    const oldTake = await ask('versions', {
      revision: before.revision,
      name: 'sampled',
      track: 1,
      from: 120,
      to: 900,
      at: 4000,
    });
    assert.equal(oldTake.isError, false, oldTake.content[0].text);
    assert.equal(oldTake.structuredContent.committed, false);
    assert.ok(oldTake.structuredContent.draft_id);
    assert.deepEqual((await ask('score')).structuredContent, before);
    console.log(
      'Review-only transport: 24 tools, 7 unavailable actions and 3 direct commits refused, draft audition and proposal, score unchanged',
    );
  } finally {
    await reviewer.close();
  }
  console.log(
    'OK: 31 tools, stereo levels, MCP SDK, acoustic preview, prompts/resources, keyboard map, tempo, automation, compact score, counterline, sections, intonation, piano roll, draft preview/apply, conflict, WAV transcription/delivery/proposal, import, restore, WAV/MIDI/Scala/Lada/stems',
  );
} finally {
  await client.close();
  await rm(dir, { recursive: true, force: true });
}
