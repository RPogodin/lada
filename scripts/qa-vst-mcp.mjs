// Exercise a real pair of VST3s with a separate stdio MCP process. Use
// MCP_SDK as in mcp-smoke.mjs. No files are installed in the user's DAW.
import assert from 'node:assert/strict';
import tap from './qa-rift-sample.cjs';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { tmpdir } from 'node:os';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
const sdk = process.env.MCP_SDK || '@modelcontextprotocol/sdk';
const { Client } = await import(sdk + '/client/index.js');
const { StdioClientTransport } = await import(sdk + '/client/stdio.js');
const helper = 'Lada Rift.vst3/Contents/Helpers/lada-vst-mcp';
const command = resolve(
  process.argv[2] || join(process.env.INSTRUMENT_BUILD || 'target/instruments', helper),
);
const commandArgs = command.endsWith('/lada-vst-mcp') ? [] : ['mcp', '--vst'];
const root = await mkdtemp(join(tmpdir(), 'lada-vst-'));
const env = { ...process.env, LADA_HOME: root };
const client = new Client({ name: 'Lada VST3 QA', version: '1' }, { capabilities: {} });
const call = (name, args = {}) => client.callTool({ name, arguments: args });
const read = async (name, args) => {
  const response = await call(name, args);
  assert(!response.isError, name + ' ' + response.content[0].text);
  return response.structuredContent;
};
const deny = async (name, args) => {
  const response = await call(name, args);
  assert.equal(response.isError, true, 'unexpected success ' + name);
};
const host = spawn('scripts/test-instruments.sh', ['links'], { env, stdio: ['pipe', 'pipe', 'inherit'] });
const exited = new Promise((resolve, reject) => {
  host.once('error', reject);
  host.once('exit', resolve);
});
const lines = createInterface({ input: host.stdout })[Symbol.asyncIterator]();
const wait = async (name) => {
  while (true) {
    const { value, done } = await lines.next();
    assert(!done, 'host stopped before ' + name);
    if (value.startsWith('test:')) {
      assert.equal(value, 'test:' + name);
      console.log(value);
      return;
    }
  }
};
const next = () => host.stdin.write('continue\n');
try {
  await wait('private');
  await client.connect(new StdioClientTransport({ command, args: commandArgs, env }));
  assert.equal(client.getServerVersion().name, 'lada-vst');
  assert.equal((await client.listTools()).tools.length, 7);
  assert.deepEqual(
    (await client.listPrompts()).prompts.map((p) => p.name),
    ['design_sound'],
  );
  assert((await client.getPrompt({ name: 'design_sound' })).messages[0].content.text.includes('vst_propose'));
  await assert.rejects(client.readResource({ uri: 'lada://score' }));
  await deny('edit', {});
  await deny('score', {});
  await deny('vst_capture', { instance: '../private' });
  await assert.rejects(call('vst_apply', { draft_id: 'guess' }), { code: -32602 });
  assert.deepEqual((await read('vst_list')).instances, []);
  next();
  await wait('shared');
  const { instances } = await read('vst_list');
  assert.equal(instances.length, 2);
  assert.deepEqual(instances.map((v) => v.kind).sort(), ['rift', 'wave']);
  const drafts = {},
    bases = {},
    ids = {};
  for (const item of instances) {
    const { kind, instance, code } = item;
    assert.equal(code, instance.slice(0, 6));
    assert(!('proof' in item));
    ids[kind] = instance;
    const base = await read('vst_capture', { instance });
    bases[kind] = base;
    assert.equal(base.kind, kind);
    assert.equal(base.edo, 24);
    assert.equal(base.transpose, -24);
    assert.equal(base.pitch_source, 'keyboard');
    assert.equal(base.key69_hz, 220);
    assert.equal(base.bpm, 129.5);
    assert.equal(base.applied, false);
    const controls = await read('vst_controls', { kind });
    const presets = await read('vst_search', { kind });
    const draft_id = base.draft_id;
    const rift = kind === 'rift';
    if (rift) {
      assert.equal(base.phrase.notes, 4);
      assert.equal(base.phrase.close_ratio, 1);
      assert(controls.direction.includes('warmer'));
      assert.equal(presets.total, 100);
      const picks = await read('vst_search', { kind, for_draft: draft_id });
      assert.equal(picks.total, 8);
      assert.deepEqual(picks.profile, base.phrase);
      const top = picks.instruments[0];
      const suggestion = await read('vst_patch', { draft_id, preset: top.id, fit: 100 });
      for (const [k, v] of Object.entries(top.fitted)) assert.equal(suggestion.patch.settings[k], v);
      await deny('vst_search', { kind, for_draft: draft_id, like: 17 });
      assert.equal((await read('vst_search', { kind, query: 'невесомость' })).total, 12);
      assert.equal((await read('vst_search', { kind, query: 'blast' })).total, 12);
      assert((await read('vst_search', { kind: 'rift', query: 'призма космос' })).total > 0);
    } else {
      assert.equal(base.phrase, null);
      assert(controls.fields.mix);
      assert.equal(presets.total, 208);
      await deny('vst_search', { kind, like: 8 });
      await deny('vst_search', { kind, for_draft: draft_id });
      await deny('vst_patch', { draft_id, fit: 50 });
      await deny('vst_patch', { draft_id, borrow: { part: 'attack', preset: 3 } });
      await deny('vst_patch', { draft_id, set: { table_a: 'untrusted' } });
    }
    const stroke = [
      [0, 12, 16],
      [200, 72, 49],
      [400, 22, 17],
    ];
    if (rift) {
      const combined = await read('vst_patch', {
        draft_id,
        preset: 73,
        borrow: { part: 'hold', preset: 65 },
      });
      assert.equal(combined.patch.settings.family, 'flux');
      assert.equal(combined.patch.settings.arrival, 'prism');
      assert.equal(combined.patch.settings.punch, 93);
      assert.equal(combined.patch.settings.charge, true);
      const cool = await read('vst_patch', { draft_id: combined.draft_id, set: { charge: false } });
      assert.equal(cool.patch.settings.charge, false);
      await deny('vst_patch', { draft_id, set: { charge: 'maybe' } });
      const burst = await read('vst_audition', { draft_id: cool.draft_id, pattern: 'burst', keys: [48] });
      assert.equal(burst.applied, false);
      assert.equal(combined.patch.settings.bloom, 66);
      for (const [part, first] of [
        ['attack', 73],
        ['hold', 65],
      ]) {
        const ranked = await read('vst_search', { kind, like: combined.patch.settings, part });
        assert.equal(ranked.instruments[0].id, first);
      }
      const played = await read('vst_patch', { draft_id, stroke });
      assert.equal(played.patch.travel_ms, 400);
      assert.deepEqual(played.patch.settings.path[2], [72, 49]);
    } else await deny('vst_patch', { draft_id, stroke });
    await deny('vst_patch', { draft_id, edo: 12 });
    const imprint_wav = tap().toString('base64');
    if (rift) {
      const probe = await read('vst_patch', { draft_id, imprint_wav });
      assert.equal(probe.patch.settings.imprint[1].length, 32);
      assert(Math.abs(probe.patch.settings.ringing[0][0][2] - 200) <= 5);
      assert(!JSON.stringify(probe).includes(imprint_wav));
    } else await deny('vst_patch', { draft_id, imprint_wav });
    await deny('vst_patch', { draft_id, preset: 3, imprint_wav });
    await deny('vst_patch', { draft_id, set: { reference_hz: 432 } });
    await deny('vst_patch', { draft_id, preset: 0 });
    const a = await read('vst_patch', {
      draft_id,
      preset: 3,
      name: 'First',
      ...(rift ? { set: { punch: 82 }, fit: 80 } : { set: { ratio: '13:8' } }),
    });
    const b = await read('vst_patch', {
      draft_id,
      name: 'Second',
      ...(rift ? { direction: 'warmer', amount: 66 } : { set: { mix: 86 } }),
    });
    assert.equal(b.edo, 24);
    assert.equal(b.transpose, base.transpose);
    await deny('vst_patch', { draft_id, transpose: 0 });
    assert.equal(b.capture_id, base.capture_id);
    drafts[kind] = [a.draft_id, b.draft_id];
    const play = { draft_id: b.draft_id, compare_to: a.draft_id, keys: [48, 49], ms: 250 };
    const audio = await call('vst_audition', play);
    assert(!audio.isError, audio.content[0].text);
    const info = audio.structuredContent.comparison;
    const bytes = Buffer.from(audio.content[1].data, 'base64');
    assert.equal(bytes.toString('ascii', 0, 4), 'RIFF');
    assert.equal(bytes.readUInt16LE(22), 2);
    assert.equal(bytes.readUInt32LE(24), 48000);
    assert.equal(bytes.readUInt32LE(40), bytes.length - 44);
    assert.equal(info.a.frames, 3 * 48000);
    assert.equal(info.b.start_frame, info.a.frames + 4800);
    assert.deepEqual(info.a.hz, info.b.hz);
    assert(Math.abs(info.a.hz[0] - 220 * 2 ** (-21 / 24)) < 1e-6);
    assert(Math.abs(Math.log2(info.b.hz[1] / info.b.hz[0]) * 1200 - 50) < 1e-6);
    assert(info.a.levels.true_peak_dbtp < 0 && info.b.levels.true_peak_dbtp < 0);
    assert(!bytes.subarray(44, 44 + info.a.frames * 4).equals(bytes.subarray(44 + info.b.start_frame * 4)));
    const chords = await read('vst_audition', { draft_id: b.draft_id, pattern: 'chords', keys: [48] });
    assert.equal(chords.hz.length, 8);
    assert.equal(chords.applied, false);
    assert(Math.abs(Math.log2(chords.hz[1] / chords.hz[0]) * 1200 - 350) < 1e-6);
    await deny('vst_audition', { ...play, pattern: 'chords' });
    await deny('vst_audition', { ...play, keys: [128] });
    await deny('vst_propose', { draft_ids: [] });
    await deny('vst_propose', { draft_ids: [a.draft_id, a.draft_id] });
    const response = await read('vst_propose', { draft_ids: drafts[kind] });
    assert(response.pending_review && !response.applied);
    await deny('vst_propose', { draft_ids: drafts[kind] });
    assert.equal((await read('vst_capture', { instance })).name, base.name);
  }
  await deny('vst_propose', { draft_ids: [drafts.rift[0], drafts.wave[1]] });
  await deny('vst_audition', { draft_id: drafts.rift[0], compare_to: drafts.wave[1] });
  next();
  await wait('reviewed');
  assert.equal((await read('vst_capture', { instance: ids.rift })).name, 'Second');
  assert.equal((await read('vst_capture', { instance: ids.wave })).name, bases.wave.name);
  await deny('vst_propose', { draft_ids: drafts.rift });
  next();
  assert.equal(await exited, 0);
  assert.deepEqual((await read('vst_list')).instances, []);
  await deny('vst_capture', { instance: ids.wave });
  await deny('vst_patch', { draft_id: drafts.rift[0], preset: 1 });
  assert.deepEqual(await readdir(root), ['vst-links']);
  assert.deepEqual(await readdir(join(root, 'vst-links')), []);
  console.log('VST3 MCP window isolation, offline stereo A/B, human review and revocation OK');
} finally {
  host.stdin.end();
  await client.close();
  await exited;
  await rm(root, { force: true, recursive: true });
}
