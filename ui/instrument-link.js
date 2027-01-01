// An invitation belongs to this editor and ends when the editor closes.
// Remote proposals stay silent until the musician selects a row.
function instrumentLink() {
  const toggle = $('#unitMCP');
  const menu = $('#linkMenu');
  let code = '',
    count = 0,
    offers = [],
    selected = -1,
    sequence = 0,
    loading = false;
  menu.innerHTML = `
    <header>
      <strong>${lab('MCP sound design', 'Подбор звука по MCP')}</strong>
      <span class="spacer"></span><code id="linkCode"></code>
      <button id="linkClose" class="icon" aria-label="${lab('Close', 'Закрыть')}">${icon('close', 15)}</button>
    </header>
    <p id="linkDetails">${
      kind === 'rift'
        ? lab(
            'A local agent can read this sound, tuning, tempo and a summary of recent notes, then offer two variations.',
            'Локальный агент увидит тембр, строй, темп и сводку по последним нотам. Он сможет прислать два варианта звука.',
          )
        : lab(
            'A local agent can read this sound, tuning and tempo, then offer two variations.',
            'Локальный агент увидит тембр, строй и темп. Он сможет прислать два варианта звука.',
          )
    }</p>
    <div id="linkInstructions">
      <details id="linkSetup">
        <summary>${lab('Set up a client', 'Подключить клиента')}</summary>
        <div class="linkActions">
          <select id="linkFormat" aria-label="${lab('Setup format', 'Формат настройки')}">
            <option value="codex">Codex</option><option value="json">MCP JSON</option>
          </select>
          <button id="linkCopy" class="action"></button>
        </div>
        <pre tabindex="0" id="linkConfig"></pre>
        <p id="linkHint"></p>
      </details>
      <p>${lab('Closing this window stops sharing.', 'При закрытии окна доступ отключится.')}</p>
    </div>
    <div id="linkReview" hidden>
      <p>${lab(
        'Switch sounds while playing. Close to return to the original.',
        'Сравнивайте звуки прямо во время игры. Закройте меню, чтобы вернуться к исходному.',
      )}</p>
      <div id="linkVariants"></div>
      <div class="linkActions">
        <button id="linkNote" class="action">${icon('play', 13)}${lab('Play note', 'Нота')}</button>
        <span class="spacer"></span>
        <button id="linkSkip" class="action">${lab('Dismiss', 'Отклонить')}</button>
        <button id="linkApply" class="primary" disabled>${lab('Use sound', 'Применить')}</button>
      </div>
    </div>
    <footer><span aria-live="polite" id="linkNotice"></span><button id="linkSwitch" class="action"></button></footer>`;
  // Producing or copying a client configuration never grants access.
  const setup = $('#linkSetup'),
    format = $('#linkFormat'),
    copy = $('#linkCopy');
  const copyText = lab('Copy', 'Скопировать');
  let setupVersion = 0,
    clearLabel;
  async function setupText(save) {
    const stamp = ++setupVersion;
    clearTimeout(clearLabel);
    copy.textContent = copyText;
    copy.disabled = true;
    $('#linkHint').textContent =
      format.value === 'codex'
        ? lab(
            'Run in Terminal, then open a new Codex session.',
            'Выполните в Терминале и откройте новую сессию Codex.',
          )
        : lab(
            'Merge lada-vst into mcpServers and restart your client.',
            'Добавьте lada-vst в mcpServers и перезапустите клиент.',
          );
    try {
      const config = await unitRequest('setup', { format: format.value, copy: save });
      if (stamp !== setupVersion) return;
      $('#linkConfig').textContent = config;
      copy.disabled = false;
      if (save) {
        copy.textContent = lab('Copied', 'Скопировано');
        clearLabel = setTimeout(() => {
          copy.textContent = copyText;
        }, 2400);
      }
    } catch (error) {
      if (stamp === setupVersion) $('#linkConfig').textContent = error.message;
    }
  }
  setup.ontoggle = () => {
    if (setup.open) setupText(false);
  };
  format.onchange = () => setupText(false);
  copy.onclick = () => setupText(true);
  const connect = $('#linkSwitch');
  const apply = $('#linkApply');
  const original = lab('Original', 'Исходный');
  function mark() {
    for (const row of menu.querySelectorAll('[data-listen]'))
      row.setAttribute('aria-pressed', String(+row.dataset.listen === selected));
    apply.disabled = selected < 0 || !offers[selected];
    $('#linkNote').classList.toggle('on', $('#labPlay')?.classList.contains('on') || false);
  }
  async function listen(i) {
    const stamp = ++sequence;
    await unitRequest('listen', { index: i < 0 ? null : i });
    if (stamp !== sequence) return;
    selected = i;
    mark();
  }
  async function get() {
    if (!code || !count || menu.hidden || loading || offers.length === count) return;
    const before = code;
    loading = true;
    try {
      const data = await unitRequest('proposals');
      if (!code || before !== code || count !== data.length || !data.length) return;
      offers = data;
      const rows = $('#linkVariants');
      rows.replaceChildren();
      for (const [i, title] of [-1, 0, 1]
        .slice(0, offers.length + 1)
        .map((i) => [i, i < 0 ? program.name : offers[i].name])) {
        const row = document.createElement('button');
        row.dataset.listen = i;
        row.className = 'action';
        const tag = document.createElement('small');
        tag.textContent = i < 0 ? original : ['A', 'B'][i];
        const text = document.createElement('span');
        text.textContent = title;
        row.title = title;
        row.append(tag, text);
        row.onclick = () => listen(i);
        rows.append(row);
      }
      mark();
      draw();
    } finally {
      loading = false;
    }
  }
  function draw() {
    const review = !!offers.length;
    const notice = count
      ? lab('New sounds', 'Новые звуки')
      : code
        ? lab('Window shared', 'Окно доступно')
        : '';
    toggle.title = notice || lab('Share this instrument via MCP', 'Открыть доступ по MCP');
    toggle.setAttribute('aria-label', 'MCP · ' + toggle.title);
    toggle.classList.toggle('linked', !!code);
    toggle.classList.toggle('waiting', !!count);
    toggle.querySelector('span').textContent = count || '';
    $('#linkCode').textContent = code;
    $('#linkCode').hidden = !code;
    $('#linkDetails').hidden = review;
    $('#linkInstructions').hidden = review;
    $('#linkReview').hidden = !review;
    $('#linkNotice').textContent = review ? lab('Sharing', 'Окно доступно') : notice;
    connect.classList.toggle('primary', !code);
    connect.textContent = code
      ? lab('Stop sharing', 'Отключить')
      : lab('Share this window', 'Открыть доступ к этому окну');
  }
  function show(visible) {
    menu.hidden = !visible;
    toggle.setAttribute('aria-expanded', String(visible));
    if (visible) get().catch(fail);
    else {
      ++sequence;
      if (code && count) unitRequest('listen', { index: null }).catch(fail);
      selected = -1;
      mark();
    }
  }
  function close() {
    show(false);
    toggle.focus({ preventScroll: true });
  }
  toggle.onclick = () => show(menu.hidden);
  $('#linkClose').onclick = close;
  document.addEventListener('pointerdown', (e) => {
    if (!menu.hidden && !e.target.closest('#linkMenu,#unitMCP,#waveKeys,#labPlay,#waveHold')) show(false);
  });
  document.addEventListener('keydown', (e) => {
    if (!menu.hidden && e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  });
  connect.onclick = async () => {
    connect.disabled = true;
    try {
      const next = await unitRequest('link', { enabled: !code });
      refresh({ link: next });
    } finally {
      connect.disabled = false;
    }
  };
  $('#linkNote').onclick = () => $('#labPlay').click();
  async function dismiss() {
    await unitRequest('proposals', { dismiss: true });
    refresh({ link: code });
    close();
  }
  $('#linkSkip').onclick = dismiss;
  apply.onclick = async () => {
    const choice = offers[selected];
    if (!choice) return;
    apply.disabled = true;
    try {
      await writing;
      const current = await unitRequest('state');
      if (offers[selected] !== choice || menu.hidden) return;
      base = studioCopy(current);
      adopt({ ...current, name: choice.name, [kind]: choice[kind] }, false);
      if (await pushProgram()) await dismiss();
    } finally {
      mark();
    }
  };
  function refresh(status) {
    const next = status.link || '',
      n = status.proposals || 0;
    if (next === code && n === count) {
      if (selected >= 0 && status.trying === false) {
        selected = -1;
        mark();
      }
      if (!menu.hidden) get().catch(fail);
      return;
    }
    ++sequence;
    code = next;
    count = n;
    selected = -1;
    offers = [];
    draw();
    get().catch(fail);
  }
  draw();
  return refresh;
}
