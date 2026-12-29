// Compare an octave Scala file with a candidate EDO before changing any notes.
async function scalaPanel() {
  if (armed) finishRecord();
  await queue;
  if (playing) await transport('pause');
  const rev = revision,
    initial = p.edo,
    track = trackID;
  let source;
  try {
    source = await rpc('scaleFile', { revision: rev, format: 'scl' });
  } catch (error) {
    return fail(error);
  }
  if (!source) return;
  if (rev !== revision) return fail(uiText('Проект изменился. Откройте шкалу заново'));
  let fit = source.fit,
    action = 0,
    debounce,
    markTimer;
  const { name, scl, description, cents, choices } = source;
  const recommended = source.recommended_edo;
  const variants = choices.filter((v) => v.distinct || v.edo === initial).slice(0, 7);
  form(
    uiText('Шкала Scala'),
    uiText`
    <div class="row"><h3 class="spacer" id="scTitle" title="${esc(name)}">${esc(description || name)}</h3>
      <small>${cents.length} ст. · ${source.equal_edo ? source.equal_edo + ' EDO' : uiText('октава 2/1')}</small>
    </div>
    <div class="stack tight">
      <small>Сетки и наибольшее отклонение от файла</small>
      <div id="scChoices" class="row">${variants
        .map(
          (v) => `<button type="button" class="action" data-grid="${v.edo}">
        <b>${v.edo} EDO</b><small>${v.distinct ? fmt(v.max_cents, 2) + ' ¢' : uiText('совпадения')}</small></button>`,
        )
        .join('')}</div>
    </div>
    <div class="fields three">${num('scGrid', uiText('Сетка EDO'), fit.edo, 2, 600)}
      ${num('scTonic', uiText('Тоника от A4'), fit.settings?.tonic ?? 0, 0, fit.edo - 1)}
      <label>Существующие ноты<select id="scKeep">${opt('yes', uiText('Сохранить высоту'))}${opt('no', uiText('К шагам EDO'))}</select></label>
    </div>
    <div class="stack tight">
      <div class="row"><strong class="spacer" id="scSummary"></strong><small id="scDeviation"></small></div>
      <div id="scCompare"><table aria-label="Сравнение ступеней шкалы Scala и EDO"><thead><tr>
        <th>№</th><th>Файл, ¢</th><th>Шаг EDO</th><th>Сетка, ¢</th><th>Разница, ¢</th><th>Поправка, ¢</th>
      </tr></thead><tbody></tbody></table></div>
    </div>
    <div class="row">
      <button type="button" id="scRaw" class="action">${icon('play', 15)}Из файла</button>
      <button type="button" id="scApprox" class="action">${icon('play', 15)}<span></span></button>
      <button type="button" id="scStop" title="Остановить" aria-label="Остановить">${icon('stop', 15)}</button>
      <span class="spacer"></span>${check('scFold', uiText('Свернуть сетку до лада'), fit.steps.length < fit.edo)}
    </div>
    <small>В проекте останется равномерная сетка. Точные интервалы файла можно восстановить по столбцу «Поправка» в параметрах отдельных нот. Настройка A4 сохраняется.</small>`,
    async () => {
      if (!fit?.settings || fit.edo !== +input.value || rev !== revision)
        throw Error(uiText('Проверьте сетку и дождитесь расчёта'));
      const next = $('#scFold').checked;
      stop();
      await edit(uiText('Импорт шкалы Scala'), [
        { ...fit.settings, tonic: +tonic.value, keep_pitch: keep.value === 'yes' },
      ]);
      fold = next;
      localStep = null;
      rememberPiano({ folded: fold });
      rebuild();
      focusNotes(false);
    },
    720,
    uiText('Применить лад'),
  );
  const input = $('#scGrid'),
    tonic = $('#scTonic'),
    keep = $('#scKeep'),
    save = $('#form [type="submit"]'),
    map = $('#scCompare'),
    rows = map.querySelector('tbody'),
    original = $('#scRaw'),
    approx = $('#scApprox'),
    summary = $('#scSummary');
  function stop() {
    clearTimeout(markTimer);
    original.classList.remove('on');
    approx.classList.remove('on');
    return rpc('off', { token: 9802 }).catch(fail);
  }
  async function listen(raw) {
    if (rev !== revision) return fail(uiText('Партитура обновлена. Откройте шкалу заново'));
    if (!fit || (!raw && !fit.settings) || !tonic.reportValidity()) return;
    const button = raw ? original : approx;
    const old = button.classList.contains('on');
    stop();
    if (old) return;
    const token = action;
    button.classList.add('on');
    try {
      await rpc('scalePreview', {
        revision: rev,
        track,
        edo: fit.edo,
        tonic: tonic.valueAsNumber,
        scale: raw ? [] : fit.settings.scale,
        ...(raw ? { scl } : {}),
      });
      if (!button.isConnected || token !== action) return;
      markTimer = setTimeout(
        () => button.classList.remove('on'),
        (cents.length + 1) * (cents.length >= 32 ? 93.75 : 213.55) + 240,
      );
    } catch (error) {
      stop();
      fail(error);
    }
  }
  original.onclick = () => listen(true);
  approx.onclick = () => listen(false);
  $('#scStop').onclick = stop;
  const fixed = (v) => (Math.abs(v) < 0.005 ? '0,00' : (v > 0 ? '+' : '') + fmt(v, 2));
  function paintFit(result) {
    fit = result.fit;
    const { edo, settings, steps, fine_cents } = fit;
    const valid = !!settings;
    tonic.max = edo - 1;
    tonic.value = settings?.tonic ?? mod(Math.round((p.tonic * edo) / initial), edo);
    keep.disabled = edo === initial;
    save.disabled = approx.disabled = !valid;
    original.disabled = false;
    approx.querySelector('span').textContent = edo + ' EDO';
    summary.textContent = valid
      ? (edo === initial ? uiText('Текущая сетка') : edo === recommended ? uiText('Предложенная сетка') : uiText('Выбранная сетка')) +
        ' · ' +
        edo +
        ' EDO'
      : recommended
        ? uiText('Несколько ступеней совпадают. Попробуйте ') + recommended + ' EDO'
        : uiText('Нет сетки до 600 EDO без совпадений');
    summary.classList.toggle('bad', !valid);
    $('#scDeviation').textContent =
      uiText('Макс. ') + fmt(fit.max_cents, 2) + ' ¢　RMS ' + fmt(fit.rms_cents, 2) + ' ¢';
    for (const button of $$('#scChoices button')) button.classList.toggle('on', +button.dataset.grid === edo);
    rows.innerHTML = steps
      .map((step, i) => {
        const bad = step === steps[i - 1] || step === steps[i + 1] || step === edo;
        const correction = fine_cents[i];
        return `<tr class="${bad ? 'bad' : ''}"><td>${i}</td><td>${fmt(cents[i], 2)}</td><td>${step}</td>
        <td>${fmt((1200 * step) / edo, 2)}</td><td>${fixed(-correction)}</td><td>${fixed(correction)}</td></tr>`;
      })
      .join('');
    map.scrollTop = 0;
  }
  function update(immediate = false) {
    const id = ++action;
    clearTimeout(debounce);
    stop();
    fit = null;
    original.disabled = approx.disabled = save.disabled = true;
    if (!input.validity.valid) return;
    const edo = +input.value;
    debounce = setTimeout(
      async () => {
        try {
          const r = await rpc('scaleFit', { revision: rev, scl, edo });
          if (id === action && input.isConnected) paintFit(r);
        } catch (error) {
          if (id === action && input.isConnected) fail(error);
        }
      },
      immediate ? 0 : 95,
    );
  }
  input.oninput = () => update(false);
  $('#scChoices').onclick = (e) => {
    const button = e.target.closest('button');
    if (button) {
      input.value = button.dataset.grid;
      update(true);
    }
  };
  whenPanelCloses(() => {
    action++;
    clearTimeout(debounce);
    stop();
  });
  paintFit(source);
}
