// UI-only supplemental fixture used by backup-verified.md.
// Run via agent-browser eval in page-cli-backup after browser-fixture.js.
// Synthetic dialogs/RPC only. No native picker, filesystem, Socket, or model calls.
// Product source and shared browser-fixture.js are unchanged.
(() => {
  const original = window.__TAURI_INTERNALS__.invoke;
  const q = window.__BACKUP_QA__ = {
    calls: [], queue: [], pending: null,
    focus: () => ({
      text: document.activeElement?.textContent,
      tag: document.activeElement?.tagName,
      dialog: document.activeElement?.closest('[role="dialog"]')?.getAttribute('aria-label'),
    }),
  };
  q.reply = (value, error) => {
    const p = q.pending;
    q.pending = null;
    error ? p.reject(new Error(error)) : p.resolve(value);
  };
  window.__TAURI_INTERNALS__.invoke = async (command, args = {}) => {
    if (command.startsWith('plugin:dialog|') || command === 'rpc' && args.method.startsWith('backup.')) {
      q.calls.push({ command, args });
      const item = q.queue.shift();
      if (!item) throw new Error('QA_FIXTURE_RESPONSE_NOT_QUEUED');
      if (item.hold) return new Promise((resolve, reject) => { q.pending = { resolve, reject }; });
      if (item.error) throw new Error(item.error);
      return item.value;
    }
    return original(command, args);
  };
  return { installed: true, url: location.href, focus: q.focus() };
})();
