// An optional route for a text chat without a local MCP client. The
// clipboard is only written after an explicit click. Paste is always manual.
function chatPanel(review) {
  const track = p.tracks.find((t) => t.id === review.track);
  if (!track || !review.id || review.revision !== revision)
    return fail(uiText('Задание изменилось. Откройте раздел MCP ещё раз'));
  const chosen = review.selected.length;
  const separate = ((!chosen && track.notes.length > 0) || chosen > 480) && p.tracks.length < 32;
  modal(
    uiText('Обмен через чат'),
    uiText`
    <div class="stack" id="chatDesk">
      <div class="row">
        <b id="chHeading">${esc(track.name)}　· ${timeAt(review.from)} — ${timeAt(review.to)}　· ${gridName()}</b>
        <button id="chBack" class="withText">${icon('left', 14)}К заданию</button>
      </div>
      <div class="row" id="chOptions">
        ${check('chBacking', uiText('Включить сопровождение'), false)}
        ${check('chSeparate', uiText('Ответ на новой дорожке'), separate)}
      </div>
      <small id="chScope" aria-live="polite"></small>
      <div id="chPair">
        <div class="stack tight">
          <div class="row"><label for="chPrompt">1　Задание</label>
          <button type="button" class="action withText" id="chCopy">${icon('copy', 14)}<span>Скопировать</span></button></div>
          <textarea id="chPrompt" readonly spellcheck="false"></textarea>
          <small>Проверьте текст слева. Вставьте его в ChatGPT или другой чат. Lada сама ничего не отправляет.</small>
        </div>
        <div class="stack tight">
          <div class="row"><label for="chAnswer">2　Ответ</label><small id="chCounter">JSON</small></div>
          <textarea id="chAnswer" placeholder="Вставьте ответ целиком через ⌘V. Можно оставить обрамление блока JSON." autocapitalize="off" autocomplete="off" autocorrect="off" spellcheck="false"></textarea>
          <small>Можно сравнить до четырёх вариантов. Проект изменится только после вашего выбора.</small>
        </div>
      </div>
      <div id="chFeedback" aria-live="polite"></div>
      <div class="row">
        <small>Ноты в тиках от начала фрагмента　·　960 на четверть</small>
        <button id="chSubmit" class="primary big">Проверить и сравнить</button>
      </div>
    </div>`,
    826,
  );
  const scope = $('#chatDesk'),
    backing = $('#chBacking'),
    clone = $('#chSeparate'),
    copy = $('#chCopy'),
    text = $('#chPrompt'),
    submit = $('#chSubmit'),
    reply = $('#chAnswer'),
    note = $('#chFeedback');
  clone.disabled = p.tracks.length === 32 || chosen > 480;
  let ready = false,
    busy = false,
    version = 0,
    timeout;
  function message(value, error = false) {
    note.textContent = value;
    note.classList.toggle('error', error);
  }
  function update() {
    submit.disabled = !ready || busy || !reply.value.trim();
    copy.disabled = !ready || busy;
    $('#chCounter').textContent = reply.value.length ? uiText('Знаков ') + reply.value.length : 'JSON';
  }
  async function render() {
    const n = ++version;
    ready = false;
    message('');
    update();
    text.value = '';
    $('#chScope').textContent = uiText('Готовлю фрагмент…');
    try {
      const result = await rpc('chatPrompt', {
        id: review.id,
        backing: backing.checked,
        separate: clone.checked,
      });
      if (!scope.isConnected || n !== version) return;
      text.value = result.text;
      text.scrollTop = 0;
      $('#chScope').textContent =
        uiText('Нот в сообщении — ') +
        result.shown +
        '　· ' +
        result.destination +
        (result.omitted ? uiText('　· Пропущено нот ') + result.omitted : '') +
        (result.tempo_omitted ? uiText('　· Пропущено смен темпа ') + result.tempo_omitted : '');
      if (!clone.checked && result.muted)
        message(uiText('Эта партия сейчас не слышна в миксе. Можно дать ответу отдельную дорожку.'));
      if (reply.value.trim()) message(uiText('Условия изменились. Проверьте, подходит ли ответ для нового места.'));
      ready = true;
    } catch (e) {
      if (!scope.isConnected || n !== version) return;
      $('#chScope').textContent = uiText('Задание недоступно');
      message(e.message || String(e), true);
    }
    update();
  }
  copy.onclick = async () => {
    if (!ready || busy) return;
    const value = text.value;
    try {
      const copied = await rpc('copySetup', { text: value });
      if (!scope.isConnected || text.value !== value) return;
      if (!copied) {
        text.focus();
        text.select();
        message(uiText('Скопируйте выделенный текст через ⌘C'));
        return;
      }
      const label = copy.querySelector('span');
      label.textContent = uiText('Скопировано');
      clearTimeout(timeout);
      timeout = setTimeout(() => (label.textContent = uiText('Скопировать')), 2100);
      reply.focus();
    } catch (e) {
      if (scope.isConnected) message(e.message || String(e), true);
    }
  };
  reply.oninput = () => {
    if (note.classList.contains('error') && ready) message('');
    update();
  };
  submit.onclick = async () => {
    if (!ready || busy) return;
    const previous = clone.disabled;
    busy = backing.disabled = clone.disabled = reply.readOnly = $('#chBack').disabled = true;
    update();
    message(uiText('Проверяю варианты…'));
    try {
      await rpc('chatResponse', { id: review.id, separate: clone.checked, text: reply.value });
      if (scope.isConnected) await mcpPanel();
    } catch (e) {
      if (!scope.isConnected) return;
      message(e.message || String(e), true);
      busy = backing.disabled = reply.readOnly = $('#chBack').disabled = false;
      clone.disabled = previous;
      update();
      reply.focus();
    }
  };
  backing.onchange = clone.onchange = render;
  $('#chBack').onclick = mcpPanel;
  whenPanelCloses(() => clearTimeout(timeout));
  render();
}
