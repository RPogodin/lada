// The review window owns acceptance and feedback. Expose a private
// keyboard audition, even for an empty or currently unselected track.
async function waveReview(review, index, owner) {
  const ctx = await studioContext();
  if (ctx.rev !== review.revision) return studioStale();
  const result = await rpc('waveReview', { id: review.id, index, revision: ctx.rev });
  if (!owner.isConnected || !dialog.open) return;
  if (ctx.rev !== revision) return studioStale();
  const track = p.tracks.find((v) => v.id === result.track);
  const chosen = result.sounds.find((v) => v.index === index);
  if (!track || !chosen) return studioStale();
  const feedback = $('#feedback').value;
  const fullMap = $('#reviewAll')?.checked;
  const mode = $('#waveReviewMode')?.value;
  ctx.proposals = result.sounds;
  ctx.chosen = chosen;
  if (ctx.t.id !== track.id) {
    ctx.t = track;
    ctx.notes = [];
  }
  ctx.back = async () => {
    await mcpPanel({ notes: fullMap !== undefined });
    const button = $('[data-wave-review="' + index + '"]');
    if (!button || $('#agentBody')?.dataset.reviewId !== review.id) return;
    $('#feedback').value = feedback;
    if (fullMap && $('#reviewAll')) $('#reviewAll').checked = true;
    if (mode && $('#waveReviewMode')) $('#waveReviewMode').value = mode;
    $('[data-inspect="' + index + '"]')?.click();
    button.focus({ preventScroll: true });
  };
  return waveEditor(ctx);
}

// If the notes are identical, let people play the sounds without going
// through the note map. Keep the map available for the full review range.
function waveComparison(review, { track, sounds }, decide) {
  const part = p.tracks.find((v) => v.id === track);
  if (!part || review.revision !== revision) return studioStale();
  const first = part.notes.find((n) => n.start < review.to && n.start + n.duration > review.from);
  const original =
    part.external?.name ||
    part.patch_name ||
    part.sample?.name ||
    (part.tone.pure ? uiText('Синус') : bank[part.instrument - 1]?.name);
  const choices = [{ index: -1, take: uiText('Оригинал'), name: original, patch: part.wave }, ...sounds];
  const playback = (index) => lab('Play sound ', 'Прослушать звук ') + (index + 2);
  const row = ({ index: i, name, take, patch }) => {
    const desc = review.takes[i]?.description;
    const hint = lab('Play and edit a copy in Wave', 'Сыграть и настроить копию в Wave');
    const interval = patch && (waveFraction(patch.tune) || signed(fmt(patch.tune, 2)) + ' ¢');
    const tuning = patch?.snap_b ? gridName() + ' · ' : '';
    return `<div class="waveOffer" data-offer="${i}">
      <button class="action" data-hear="${i}" aria-keyshortcuts="${i + 2}" title="${playback(i)}" aria-label="${esc(playback(i) + ' · ' + take)}"><kbd>${i + 2}</kbd>${icon('play', 14)}</button>
      <div class="waveOfferInfo"><h3>${esc(take)}</h3>
        <small>${esc(name)}${desc ? ' · ' + esc(desc) : ''}</small>
      </div>
      ${
        patch
          ? `<div class="waveOfferPair">
        <div><canvas aria-hidden="true"></canvas><canvas aria-hidden="true"></canvas></div>
        <small>${esc('B / A · ' + tuning + interval)}</small>
      </div>`
          : '<div></div>'
      }
      <div class="waveOfferButtons">${
        i >= 0
          ? `<button type="button" class="action" data-wave-review="${i}" title="${hint}">${icon('wave', 14)}Wave</button>
       <button class="primary" data-accept="${i}">${uiText('Принять')}</button>`
          : ''
      }
      </div>
    </div>`;
  };
  const one = lab('One note', 'Одна нота') + ' · ' + pitch(first?.step ?? 0).name;
  modal(
    lab('Compare sounds', 'Сравнить звуки') + ' · Lada Wave',
    `<div class="stack" id="agentBody" data-review-id="${esc(review.id)}">
      <div class="waveCompareBar">
        <strong title="${esc(part.name)}">${esc(part.name)}</strong>
        <select id="waveReviewMode" aria-label="${lab('Audition', 'Прослушивание')}">
          ${opt('note', one)}
          ${first ? opt('track', lab('Phrase', 'Партия'), true) + opt('mix', lab('In the mix', 'В миксе')) : ''}
        </select>
        <button id="stopCompare" class="action" aria-keyshortcuts="0">${icon('stop', 14)}${uiText('Стоп')} <kbd>0</kbd></button>
        <button id="waveReviewMap" class="action">${icon('chart', 14)}${lab('Note map', 'Карта нот')}</button>
        <button id="connectMcp" class="action">${icon('plug', 14)}MCP</button>
      </div>
      <div id="waveOffers" aria-label="${lab('Compare sounds', 'Сравнить звуки')}">${choices.map(row).join('')}</div>
      <label>${lab('Feedback for agent', 'Комментарий для агента')}<textarea id="feedback" maxlength="1200" placeholder="${lab('What should stay or change?', 'Что оставить, а что изменить')}"></textarea></label>
      <div class="row"><small>${lab('Press 1–', 'Клавиши 1–') + choices.length + lab(' to listen. Open Wave to play your own chords.', ' для сравнения. Чтобы сыграть свой аккорд, откройте Wave.')}</small>
        <button class="action" id="decline">${lab('Keep original', 'Оставить оригинал')}</button></div>
    </div>`,
    850,
  );
  const root = $('#waveOffers'),
    keys = $$('#waveOffers [data-hear]'),
    mode = $('#waveReviewMode');
  const active = () => root.isConnected && dialog.open;
  const report = (e) => {
    if (active()) fail(e);
  };
  const frames = new Map();
  function paint() {
    if (!active()) return;
    for (const [el, points] of frames)
      el.querySelectorAll('canvas').forEach((plot, i) =>
        waveStack(plot, [points[i]], 0, i ? '#96bfff' : '#86edc1'),
      );
  }
  const observer = new ResizeObserver(paint);
  observer.observe(root);
  for (const item of choices) {
    if (!item.patch) continue;
    const holder = root.querySelector('[data-offer="' + item.index + '"]');
    rpc('waveShape', { patch: item.patch })
      .then((points) => {
        if (!active()) return;
        frames.set(holder, points);
        paint();
      })
      .catch(report);
  }
  let serial = 0,
    target,
    timer,
    sent = false;
  function show(index) {
    clearTimeout(timer);
    target = index;
    keys.forEach((b, j) => {
      b.setAttribute('aria-pressed', String(index === j - 1));
      b.closest('.waveOffer').classList.toggle('on', index === j - 1);
    });
  }
  function stop() {
    serial++;
    show();
    if (sent) rpc('off', { token: 9816 }).catch(report);
    sent = false;
  }
  function dispose() {
    observer.disconnect();
    stop();
  }
  whenPanelCloses(dispose);
  async function hear(index) {
    if (revision !== review.revision) return studioStale();
    const item = choices[index + 1];
    const pass = ++serial;
    show(index);
    sent = true;
    try {
      const result = await rpc('hearSound', {
        revision,
        track,
        step: first?.step ?? 0,
        id: first?.id,
        mode: mode.value,
        from: review.from,
        to: review.to,
        edits: index < 0 ? [] : [{ op: 'wave', track, name: item.name, patch: item.patch }],
      });
      if (pass === serial && active()) timer = setTimeout(() => show(), result.seconds * 1000);
    } catch (e) {
      if (pass === serial) {
        stop();
        report(e);
      }
    }
  }
  show();
  keys.forEach((b) => (b.onclick = () => hear(+b.dataset.hear)));
  mode.onchange = () => {
    if (target !== undefined) hear(target);
  };
  $('#stopCompare').onclick = stop;
  $('#connectMcp').onclick = () => {
    dispose();
    connectMcp();
  };
  $('#waveReviewMap').onclick = async () => {
    const feedback = $('#feedback').value;
    dispose();
    await mcpPanel({ notes: true });
    if ($('#agentBody')?.dataset.reviewId === review.id) $('#feedback').value = feedback;
  };
  for (const b of $$('#waveOffers [data-wave-review]')) {
    b.onclick = async () => {
      stop();
      b.disabled = true;
      try {
        await waveReview(review, +b.dataset.waveReview, b);
        if (!root.isConnected) observer.disconnect();
      } catch (e) {
        report(e);
      } finally {
        b.disabled = false;
      }
    };
  }
  async function finish(index) {
    stop();
    try {
      await decide(index);
    } catch (e) {
      report(e);
    }
  }
  $('#decline').onclick = () => finish(null);
  for (const b of $$('#waveOffers [data-accept]')) b.onclick = () => finish(+b.dataset.accept);
}
