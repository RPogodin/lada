// Exercise discovery and the raw tool gates through a real MCP client.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import tap from './qa-rift-sample.cjs';

export default async function riftMcp(Client, Transport, command, root) {
  for (const review of [true, false]) {
    const client = new Client({ name: 'Rift QA', version: '1' }, { capabilities: {} });
    const call = (name, args = {}) => client.callTool({ name, arguments: args });
    const read = async (name, args) => {
      const result = await call(name, args);
      assert(!result.isError, name + ' ' + result.content[0].text);
      return result.structuredContent;
    };
    try {
      await client.connect(
        new Transport({
          command,
          args: [
            'mcp',
            '--rift',
            ...(review ? ['--review-only'] : []),
            '--workspace',
            join(root, review ? 'Review' : 'Direct'),
          ],
        }),
      );
      assert.equal(client.getServerVersion().name, 'lada-rift');
      const list = (await client.listTools()).tools;
      const names = list.map((t) => t.name);
      assert.equal(names.length, review ? 11 : 13);
      assert(!names.includes('edit') && !names.includes('wave_patch'));
      assert.equal(names.includes('rift_apply'), !review);
      assert.equal(names.includes('rift_save'), !review);
      assert.deepEqual(
        (await client.listPrompts()).prompts.map((p) => p.name),
        ['design_sound'],
      );
      assert(
        (await client.getPrompt({ name: 'design_sound' })).messages[0].content.text.includes('rift_fit'),
      );
      assert(
        (await client.readResource({ uri: 'lada://guide/editing' })).contents[0].text.includes('rift_patch'),
      );
      const { revision } = await read('score', { limit: 0 });
      const target = { revision, track: 1 };
      const picks = await read('rift_search', { for_track: target });
      assert.equal(picks.total, 8);
      assert.equal(new Set(picks.instruments.map((v) => v.id)).size, 8);
      const top = picks.instruments[0];
      const firstFit = await read('rift_fit', { ...target, preset: top.id });
      for (const [k, v] of Object.entries(top.fitted)) assert.equal(firstFit.patch.settings[k], v);
      assert.deepEqual(picks.profile, firstFit.profile);
      for (const args of [
        { for_track: target, like: 8 },
        { for_track: { ...target, revision: 0 } },
        { for_track: { ...target, ids: [9999999] } },
      ])
        assert((await call('rift_search', args)).isError);
      const found = await read('rift_search', { family: 'strike' });
      assert.equal(found.total, 8);
      assert.equal((await read('rift_search')).total, 100);
      assert.equal((await read('rift_search', { query: 'предметы' })).total, 4);
      assert.equal((await read('rift_search', { query: 'object' })).total, 4);
      for (const [en, ru] of [
        ['blast', 'выстрел'],
        ['weightless', 'невесомость'],
      ]) {
        const results = await read('rift_search', { query: en });
        assert.equal(results.total, 12);
        assert.deepEqual(results, await read('rift_search', { query: ru }));
      }
      for (const query of [
        'шёпот',
        'шепот',
        'стекло',
        'космос металл',
        'space metal',
        'частицы',
        'призма',
        'поток',
      ]) {
        assert((await read('rift_search', { query })).total > 0, query);
      }
      const scene = (await read('rift_search', { id: 1 })).instruments[0];
      assert.equal(scene.patch.path.length, 5);
      assert((await read('rift_parameters')).direction.includes('reverse'));
      const combined = await read('rift_patch', {
        ...target,
        preset: 73,
        borrow: { preset: 65, part: 'hold' },
      });
      const reversed = await read('rift_patch', {
        ...target,
        preset: 65,
        borrow: { preset: 73, part: 'attack' },
      });
      assert.deepEqual(combined.patch.settings, reversed.patch.settings);
      assert.equal(combined.patch.settings.arrival, 'prism');
      for (const [part, first] of [
        ['attack', 73],
        ['hold', 65],
      ]) {
        const ranked = await read('rift_search', { like: combined.patch.settings, part, limit: 8 });
        assert.equal(ranked.instruments[0].id, first);
        const fromScene = await read('rift_search', { like: first, part, offset: 1, limit: 7 });
        assert.deepEqual(ranked.instruments.slice(1), fromScene.instruments);
      }
      assert.equal((await read('rift_search', { like: 81 })).instruments[0].id, 81);
      assert.deepEqual(combined.patch.settings.path, [
        [95, 73],
        [60, 16],
        [30, 55],
        [53, 94],
        [72, 80],
      ]);
      const imprint_wav = tap().toString('base64');
      const observed = await read('rift_patch', { ...target, imprint_wav });
      assert.equal(observed.patch.settings.imprint.length, 2);
      assert.equal(observed.patch.settings.imprint[0].length, 32);
      assert.equal(observed.patch.settings.family, 'glass');
      assert(Math.abs(observed.patch.settings.ringing[0][1][0] - 2950) <= 4);
      assert(!JSON.stringify(observed).includes(imprint_wav));
      const plain = await read('rift_patch', {
        ...target,
        draft_id: observed.draft_id,
        set: { imprint: null },
      });
      assert(!plain.patch.settings.imprint);
      assert(!plain.patch.settings.ringing);
      assert.deepEqual(plain.patch.settings.path, observed.patch.settings.path);
      const original = await read('rift_patch', {
        ...target,
        preset: 1,
        set: { space: 72 },
        name: 'A · Игла',
      });
      const a = original.draft_id;
      assert(a);
      assert.equal(original.patch.settings.space, 72);
      assert.equal(original.patch.settings.charge, true);
      const steady = await read('rift_patch', {
        ...target,
        draft_id: original.draft_id,
        set: { charge: false },
      });
      assert.equal(steady.patch.settings.charge, false);
      const burst = await read('rift_audition', {
        ...target,
        draft_id: steady.draft_id,
        steps: [-12],
        pattern: 'burst',
      });
      assert.equal(burst.hz.length, 10);
      assert.equal(new Set(burst.hz).size, 1);
      const performed = await read('rift_patch', {
        ...target,
        draft_id: a,
        stroke: [
          [0, 20, 80],
          [500, 20, 80],
          [1000, 80, 0],
        ],
      });
      assert.equal(performed.patch.travel_ms, 1000);
      assert.deepEqual(performed.patch.settings.path, [
        [20, 80],
        [20, 80],
        [20, 80],
        [50, 40],
        [80, 0],
      ]);
      const branch = await read('rift_patch', { ...target, draft_id: a, direction: 'reverse' });
      assert.deepEqual(branch.patch.settings.path, [...scene.patch.path].reverse());
      const fit = await read('rift_fit', {
        ...target,
        draft_id: branch.draft_id,
        amount: 90,
        name: 'B · Вес',
      });
      const b = fit.draft_id;
      assert(fit.profile.notes > 0);
      assert.deepEqual(fit.patch.settings.path, branch.patch.settings.path);
      assert.deepEqual((await read('rift_patch', { ...target, draft_id: a })).patch, original.patch);
      const listen = await call('rift_audition', {
        ...target,
        draft_id: b,
        compare_to: a,
        steps: [-12, -11],
        velocity: 96,
        duration: 640,
      });
      assert(!listen.isError, listen.content[0].text);
      const info = listen.structuredContent.comparison;
      const pcm = Buffer.from(listen.content[1].data, 'base64');
      assert.equal(pcm.toString('ascii', 0, 4), 'RIFF');
      assert(info.a.frames > 5000 && info.b.frames > 5000);
      assert.deepEqual(info.a.hz, info.b.hz);
      assert(info.a.levels.true_peak_dbtp < 0);
      const riff = await read('rift_audition', { ...target, draft_id: b, steps: [-12], pattern: 'riff' });
      assert.equal(riff.steps.length, 10);
      assert.equal(riff.steps[0], -12);
      assert.equal(riff.notes[9][0], 3570);
      assert.equal(riff.hz.length, 10);
      assert.equal(riff.committed, false);
      assert.equal(
        (await read('preview', { ...target, draft_id: b, compare_to: a, from: 0, to: 1920 })).comparison.a
          .start_frame,
        0,
      );
      for (const [name, args] of [
        ['edit', { revision, edits: [] }],
        ['preview', { revision, edits: [] }],
        ['wave_patch', { ...target, preset: 1 }],
        ['rift_audition', { ...target, draft_id: b, steps: [0, 1], pattern: 'riff' }],
        ['rift_audition', { ...target, draft_id: b, duration: 320, pattern: 'chords' }],
        ['rift_patch', { ...target, preset: 1, imprint_wav }],
        ['rift_patch', { ...target, imprint_wav: 'file://sample.wav' }],
        ['rift_search', { like: 0 }],
        ['rift_search', { part: 'attack' }],
        ['rift_search', { like: 3, id: 1 }],
        ['rift_search', { like: 3, saved: true }],
        ['rift_patch', { ...target, preset: 0 }],
        ['rift_patch', { ...target, preset: 101 }],
        ['rift_patch', { ...target, preset: 1, set: { punch: 101 } }],
        ['rift_patch', { ...target, preset: 1, amount: 10 }],
        [
          'rift_patch',
          {
            ...target,
            preset: 1,
            stroke: [
              [0, 10, 20],
              [0, 50, 5],
            ],
          },
        ],
        [
          'rift_patch',
          {
            ...target,
            preset: 1,
            set: { bloom: 54 },
            stroke: [
              [0, 10, 20],
              [500, 50, 5],
            ],
          },
        ],
        ['rift_patch', { ...target, preset: 1, set: { path: [[50, 45]] } }],
        ['rift_patch', { ...target, preset: 1, set: { wave: 'wrong' } }],
        ['rift_fit', { ...target, draft_id: b, ids: [9999999] }],
        [
          'propose',
          {
            revision,
            review_id: '',
            takes: [
              { edits: [{ op: 'rift', track: 1, preset: 4 }], name: 'Injected', description: 'Raw edit' },
            ],
          },
        ],
      ])
        assert.equal((await call(name, args)).isError, true, name);
      const save = { ...target, draft_id: b, name: 'Orbit · Ритм', tags: 'tight' };
      const apply = { revision, draft_id: b };
      if (review) {
        assert.equal((await call('rift_save', save)).isError, true);
        assert.equal((await call('rift_apply', apply)).isError, true);
        const review_id = (await read('collaboration')).review.id;
        const offered = await read('propose', {
          revision,
          review_id,
          takes: [
            { name: 'A', description: 'Close', draft_id: a },
            { name: 'B', description: 'Fits the part', draft_id: b },
          ],
        });
        assert.deepEqual(
          offered.takes.map((v) => v.rift_track),
          [1, 1],
        );
        assert.equal((await read('score', { limit: 0 })).revision, revision);
      } else {
        const id = (await read('rift_save', save)).saved_id;
        const saved = await read('rift_search', { saved: true, query: 'ритм' });
        assert.equal(saved.instruments[0].saved_id, id);
        assert.deepEqual(
          (await read('rift_patch', { ...target, saved_id: id })).patch.settings,
          fit.patch.settings,
        );
        assert.equal((await read('rift_apply', apply)).revision, revision + 1);
        assert.equal((await call('rift_apply', apply)).isError, true);
      }
    } finally {
      await client.close();
    }
  }
  console.log(
    'Rift MCP · search, gesture, fit, measured A/B, proposals, review gates, library and single-use commit OK',
  );
}
