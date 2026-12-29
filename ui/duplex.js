// An invitation has to be chosen in the editor. The connection persists
// across dialogs so the musician can keep playing. Keep a stop control visible.
let wireState = null,
  wireTake = null,
  wireOffers = [],
  pairing = false,
  wireBusy = false,
  wirePendingClose = false;
const wireCode = (id) => id.slice(0, 6).toUpperCase();
async function disconnectWire() {
  if (wirePendingClose) return;
  wirePendingClose = true;
  try {
    const recent = await rpc('duplexStop');
    duplexNotice(null, [], recent);
    toast(uiText('Живой обмен завершён'));
  } catch (e) {
    fail(e);
  } finally {
    wirePendingClose = false;
  }
}
function duplexNotice(status, invitations, recent) {
  const updated =
    recent !== undefined && (recent?.name !== wireTake?.name || recent?.saved !== wireTake?.saved);
  if (!status && !wireState && invitations === undefined && !updated) return;
  if (invitations !== undefined) wireOffers = invitations;
  if (status?.closed) toast(status.reason || uiText('Сеанс живого обмена завершён'));
  if (recent !== undefined) wireTake = recent;
  if (updated && wireTake)
    toast(
      wireTake.saved
        ? uiText('Ответ записан во входящие Sound · ') + fmt(wireTake.seconds, 2) + uiText(' с')
        : wireTake.error,
    );
  wireState = status?.id ? status : null;
  const btn = $('#wireButton'),
    head = $('#wireHead');
  const label = wireState
    ? (wireState.ready ? uiText('Передаётся звук Lada') : uiText('Ожидание клиента')) + ' · ' + wireState.name
    : uiText('Приглашений к обмену · ') + wireOffers.length;
  btn.hidden = !wireState && !wireOffers.length && !wireTake?.retry;
  btn.classList.toggle('streaming', !!wireState);
  btn.classList.toggle('recording', !!wireState?.recording);
  btn.title =
    (wireState?.recording ? uiText('Идёт запись ответа · ') : '') + label + (wireState ? uiText(' · отключить ⌥Esc') : '');
  $('#sound').classList.toggle('streaming', !!wireState);
  head.hidden = !wireState;
  if ($('#wireOpen')) $('#wireOpen').classList.toggle('streaming', !!wireState);
  if (dialog.open && $('#wireSheet')) paintWire();
}
function paintWire() {
  const link = wireState,
    offers = $('#wireOffers'),
    sheet = $('#wireActive');
  offers.hidden = !!link;
  sheet.hidden = !link;
  $('#wireHead').hidden = !link;
  $('#wireRecent').hidden = !wireTake || !!link?.recording;
  if (wireTake) {
    const status = $('#wireTakeInfo');
    const time = wireTake.first_tick === null ? '' : uiText(' · тик ') + wireTake.first_tick;
    const gap = wireTake.gap_blocks ? uiText(' · паузы ') + fmt((wireTake.gap_blocks * 256) / 48000, 2) + uiText(' с') : '';
    const desc = wireTake.saved
      ? wireTake.name + '.wav · ' + fmt(wireTake.seconds, 2) + uiText(' с') + time + gap
      : wireTake.error;
    if (status.textContent !== desc) status.textContent = desc;
    $('#wireRetry').hidden = $('#wireDrop').hidden = !wireTake.retry;
    $('#wireTakeNotes').hidden = !wireTake.saved || wireTake.seconds < 0.1;
  }
  if (!link) {
    const stamp = JSON.stringify(wireOffers);
    if (offers.dataset.stamp !== stamp) {
      offers.dataset.stamp = stamp;
      offers.innerHTML = wireOffers.length
        ? uiText`<h3>Приглашения</h3>${wireOffers.map((item, i) => uiText`<button data-invite="${i}">${icon('plug', 18)}<strong>${esc(item.name)}</strong><small class="number">${esc(wireCode(item.id))}</small><span class="action">Разрешить обмен</span></button>`).join('')}`
        : uiText`<div class="stack tight" id="wireEmpty"><h3>Ожидание приглашения</h3>
      <p>Попросите программу-клиент вызвать <b>sound_live</b> с действием <b>offer</b>. Сверьте имя и код. Приглашение действует три минуты.</p></div>`;
      for (const row of $$('[data-invite]')) {
        const invitation = wireOffers[+row.dataset.invite];
        row.onclick = async () => {
          if (pairing || wireState) return;
          pairing = true;
          row.disabled = true;
          try {
            const active = await rpc('duplexStart', { id: invitation.id });
            duplexNotice(active, []);
          } catch (e) {
            fail(e);
          } finally {
            pairing = false;
            row.disabled = false;
          }
        };
      }
    }
    return;
  }
  const capture = link.recording;
  $('#wireArm').hidden = !!capture;
  $('#wireArm').disabled = !link.ready || wireBusy || !!wireTake?.retry;
  $('#wireFinish').hidden = $('#wireCancel').hidden = !capture;
  $('#wireFinish').disabled = wireBusy || !(capture?.blocks >= 2);
  $('#wireCancel').disabled = wireBusy;
  $('#wireElapsed').textContent = capture
    ? fmt(capture.elapsed, 1) +
      uiText(' / 30 с · ') +
      (capture.blocks ? uiText('получено ') + fmt((capture.blocks * 256) / 48000, 2) + uiText(' с') : uiText('ждём сигнал'))
    : uiText('До 30 с в WAV · входящие Sound');
  $('#wireClient').textContent = link.name + ' · ' + wireCode(link.id);
  $('#wireStatus').textContent =
    (link.ready ? uiText('Обмен идёт') : uiText('Подключение')) +
    ' · ' +
    pad(Math.floor(link.remaining / 60)) +
    ':' +
    pad(link.remaining % 60);
  $('#wireSent').textContent = fmt((link.blocks * 256) / 48000, 2) + uiText(' с');
  $('#wireReturned').textContent = fmt((link.returns * 256) / 48000, 2) + uiText(' с');
  for (let i = 0; i < 2; ++i) {
    const meter = $('#wireMeter' + i);
    const db = 20 * Math.log10(link.peaks[i] || 0.00001);
    meter.value = Math.max(0, 60 + db);
    meter.title = db < -60 ? uiText('Тишина') : fmt(db, 1) + ' dBFS';
  }
  const slider = $('#wireLevel');
  if (slider.dataset.link !== link.id) {
    slider.dataset.link = link.id;
    slider.value = link.percent;
    slider.style.setProperty('--pct', slider.value + '%');
    $('#wireValue').textContent = slider.value + '%';
  }
  $('#wireHealth').textContent = link.dropped
    ? uiText('Пропущено блоков · ') + link.dropped + ' (' + fmt((link.dropped * 256) / 48000, 3) + uiText(' с)')
    : uiText('Исходящий поток без пропусков');
  $('#wireHealth').classList.toggle('warning', !!link.dropped);
}
async function duplexPanel() {
  if (armed) finishRecord();
  const data = await rpc('duplexInfo');
  modal(
    uiText('Живой обмен звуком по MCP'),
    uiText`<div id="wireSheet" class="stack">
    <div class="row"><i>${icon('duplex', 20)}</i><b>Lada　⇄　Локальный клиент</b><span class="spacer"></span><small>48 кГц · PCM16 · стерео</small></div>
    <p>При подключении выбранная программа получает весь звук Lada, включая клавиши и предпрослушивание, и может проигрывать свой ответ. Микрофон и звук других приложений не захватываются.</p>
    <div id="wireOffers" class="stack tight"></div>
    <div id="wireActive" class="stack tight" hidden>
      <div class="row"><strong id="wireClient"></strong><span class="spacer"></span><span class="number" id="wireStatus"></span></div>
      <div id="wireMeters">
      <span>Из Lada</span><meter id="wireMeter0" min="0" max="60" aria-label="Уровень звука из Lada"></meter><output id="wireSent"></output>
      <span>Возврат</span><meter id="wireMeter1" min="0" max="60" aria-label="Уровень звука от клиента"></meter><output id="wireReturned"></output>
      </div>
      <div class="row"><span>Громкость возврата</span><input id="wireLevel" type="range" min="0" max="100" step="1" value="40" aria-label="Громкость возврата"><output id="wireValue"></output></div>
      <small id="wireHealth"></small>
      <div class="row wireCapture">
        <button id="wireArm" class="action">Записать ответ</button>
        <button id="wireFinish" class="primary" hidden>Сохранить WAV</button>
        <button id="wireCancel" hidden>Отменить запись</button>
        <span class="spacer"></span><small class="number" id="wireElapsed"></small>
      </div>
      <small>Записывается только ответ, до регулятора громкости. Через 30 секунд или при отключении WAV сохранится автоматически.</small>
      <small>Связь останется активной, когда вы вернётесь к игре. Отключить можно кнопкой наверху или клавишами ⌥Esc. Сеанс длится до 15 минут и завершается после 15 секунд без запросов.</small>
    </div>
    <div class="row" id="wireRecent" hidden><small class="spacer" id="wireTakeInfo"></small>
      <button class="action" id="wireTakeNotes" hidden>Ноты из WAV</button>
      <button class="action" id="wireRetry" hidden>Повторить запись файла</button>
      <button id="wireDrop" hidden>Отбросить</button>
    </div>
    <small>Канал работает с программами, поддерживающими sound_live. Плагин ChatGPT Sound обменивается отдельными клипами через агента в окне Sound.</small>
    <div class="actions"><button id="wireInbox" class="action">Sound и WAV</button><button class="primary" id="wireDone">К редактору</button></div></div>`,
    622,
  );
  const slider = $('#wireLevel');
  slider.oninput = () => {
    slider.style.setProperty('--pct', slider.value + '%');
    $('#wireValue').textContent = slider.value + '%';
    if (wireState) rpc('duplexVolume', { id: wireState.id, value: +slider.value }).catch(fail);
  };
  $('#wireDone').onclick = close;
  $('#wireInbox').onclick = soundPanel;
  const action = async (action) => {
    if (wireBusy) return;
    wireBusy = true;
    try {
      const state = await rpc('duplexRecord', {
        action,
        id: wireState?.id,
        tag: wireState?.recording?.tag,
        name: wireTake?.name,
      });
      duplexNotice(state.active, undefined, state.recent);
    } catch (e) {
      fail(e);
    } finally {
      wireBusy = false;
      if (dialog.open && $('#wireSheet')) paintWire();
    }
  };
  $('#wireArm').onclick = () => action('start');
  $('#wireFinish').onclick = () => action('finish');
  $('#wireCancel').onclick = () => action('cancel');
  $('#wireRetry').onclick = () => action('retry');
  $('#wireDrop').onclick = () => action('discard');
  $('#wireTakeNotes').onclick = () => transcribePanel(wireTake.name).catch(fail);
  duplexNotice(data.active, data.pending, data.recent);
}
