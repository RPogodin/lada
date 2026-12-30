// End-to-end Wave profiles over the same stdio SDK used by mcp-smoke.
import assert from 'node:assert/strict';

export default async function waveMcp(Client, StdioClientTransport, command, root) {
  async function session(flags, run) {
    const client = new Client({ name: 'Lada Wave QA', version: '1' }, { capabilities: {} });
    try {
      await client.connect(
        new StdioClientTransport({ command, args: ['mcp', ...flags, '--workspace', root] }),
      );
      const raw = (name, args = {}) => client.callTool({ name, arguments: args });
      const ok = async (name, args) => {
        const r = await raw(name, args);
        assert.equal(r.isError, false, name + ' ' + r.content[0].text);
        return r;
      };
      const call = async (name, args) => (await ok(name, args)).structuredContent;
      await run({ client, ok, call, raw });
    } finally {
      await client.close();
    }
  }
  let revision, chosen, firstAudio;
  const listen = { track: 1, steps: [-24, -23, 0], duration: 240, chord: true };
  await session([], async ({ call }) => {
    const score = await call('score', { limit: 0 });
    const fresh = await call('new_score', {
      revision: score.revision,
      title: 'Empty 24',
      edo: 24,
      bars: 1,
      bpm: 120,
    });
    revision = fresh.revision;
  });
  await session(['--wave', '--review-only'], async ({ client, ok, call, raw }) => {
    const { tools } = await client.listTools();
    assert.equal(tools.length, 10);
    assert(
      !tools.some((t) => ['edit', 'wave_apply', 'wave_save', 'new_score', 'sound_import'].includes(t.name)),
    );
    const defs = tools.find((t) => t.name === 'wave_patch').inputSchema.properties.set;
    assert.equal(defs.additionalProperties, false);
    assert.equal(defs.properties.mix.maximum, 100);
    assert(!defs.properties.table_a);
    const prompts = await client.listPrompts();
    assert.equal(prompts.prompts[0].name, 'design_sound');
    const prompt = await client.getPrompt({ name: 'design_sound', arguments: { direction: 'Bass' } });
    assert.match(prompt.messages[0].content.text, /wave_patch.*Bass/);
    const original = await call('score');
    const params = await call('wave_parameters');
    assert.equal(params.menus.shapes[15], 'Draw');
    assert.equal((await call('wave_search', { query: 'carbon' })).instruments[0].id, 8);
    const base = { revision, track: 1 };
    assert.equal((await call('wave_patch', base)).patch, null);
    const a = await call('wave_patch', { ...base, preset: 8, name: 'Test A', set: { mix: 13.5 } });
    assert(a.draft_id);
    const b = await call('wave_patch', {
      ...base,
      draft_id: a.draft_id,
      name: 'Test B',
      set: { cutoff: 1580, tune: 1199.5 },
    });
    assert(b.draft_id !== a.draft_id);
    assert.deepEqual(b.patch.settings, { ...a.patch.settings, cutoff: 1580, tune: 1199.5 });
    assert.equal((await call('wave_patch', { ...base, draft_id: a.draft_id })).name, 'Test A');
    const audio = await ok('wave_audition', { revision, ...listen, draft_id: b.draft_id });
    assert.equal(audio.content[1].mimeType, 'audio/wav');
    firstAudio = audio.content[1].data;
    const pcm = Buffer.from(firstAudio, 'base64');
    assert.equal(pcm.toString('ascii', 0, 4), 'RIFF');
    assert.equal(pcm.readUInt32LE(24), 24000);
    assert(pcm.subarray(44).some(Boolean));
    const { hz, levels } = audio.structuredContent;
    assert(Math.abs(hz[1] / hz[0] - 2 ** (1 / 24)) < 1e-8);
    assert(levels);
    assert((await raw('wave_apply', { revision, draft_id: a.draft_id })).isError);
    const { review } = await call('collaboration');
    const take = (d) => ({ name: d.name, description: 'Test sound', draft_id: d.draft_id });
    const proposal = await call('propose', { revision, review_id: review.id, takes: [take(a), take(b)] });
    assert.equal(proposal.takes.length, 2);
    assert.deepEqual(await call('score'), original);
    chosen = b.draft_id;
  });
  await session(['--wave'], async ({ client, ok, call, raw }) => {
    assert.equal((await client.listTools()).tools.length, 12);
    assert((await raw('wave_apply', { revision, draft_id: chosen })).isError);
    const a = await call('wave_patch', {
      revision,
      track: 1,
      preset: 8,
      name: 'Test B',
      set: { mix: 13.5, cutoff: 1580, tune: 1199.5 },
    });
    const args = { revision, draft_id: a.draft_id, track: 1, name: 'Night current', tags: 'WAVE favorite' };
    const saved = await call('wave_save', args);
    assert.equal((await call('score')).revision, revision);
    const mine = await call('wave_search', { saved: true, query: 'favorite night' });
    assert.equal(mine.instruments[0].saved_id, saved.saved_id);
    const copy = await call('wave_patch', { revision, track: 1, saved_id: saved.saved_id });
    const heard = await ok('wave_audition', { revision, ...listen, draft_id: copy.draft_id });
    assert.equal(heard.content[1].data, firstAudio);
    const applied = await call('wave_apply', { revision, draft_id: a.draft_id });
    assert((await raw('wave_save', args)).isError);
    assert.equal(applied.revision, revision + 1);
    assert((await raw('wave_apply', { revision, draft_id: a.draft_id })).isError);
    const audio = await ok('wave_audition', { revision: applied.revision, ...listen });
    assert.equal(audio.content[1].data, firstAudio, 'Stored patch must sound identical to the draft');
    const score = await call('score');
    assert.equal(score.tracks[0].sound, 'Test B');
    assert.equal(score.tracks[0].notes, 0);
  });
  console.log(
    'Wave MCP • review and direct, 24 EDO chord, draft branching, exact library recall, conflict and session isolation',
  );
}
