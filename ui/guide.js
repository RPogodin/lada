let guideBooks,
  guideLocation = 0;
async function guidePanel() {
  modal(uiText('Руководство Lada'), '<div id="ladaGuide" aria-busy="true"></div>', 1090);
  const host = $('#ladaGuide');
  try {
    guideBooks ??= await rpc('guide', { language: uiEnglish ? 'en' : 'ru', withIndex: true });
    if (!host.isConnected || !dialog.open) return;
    host.removeAttribute('aria-busy');
    ladaReader(host, guideBooks.books, {
      shortcuts: guideBooks.shortcuts,
      initial: guideLocation,
      remember: (i) => {
        guideLocation = i;
      },
      go: (command) => {
        close();
        if (command === 'keyboard' && keysOpen) return;
        window.ladaMenu(command);
      },
      picture: (id) => rpc('guideImage', { id }),
      copy: async (text) => {
        if (!(await rpc('copySetup', { text }))) throw Error(uiText('Не удалось скопировать'));
      },
    });
  } catch (err) {
    if (host.isConnected && dialog.open) fail(err);
  }
}
