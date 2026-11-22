import { localDateKey } from '../history-dates.mjs';
import {
  getElement,
  createElement,
  GAME_NAMES,
  GAME_ORDER,
  readStoredJSON,
  writeStoredJSON,
  metricLabel,
  displayProgress,
  progressText,
  requestJson,
  showNotice,
} from './shared.js';
// Load paginated snapshots for each selected account on the History page.
export function initHistory({ enabled }) {
  if (!enabled) return { load: async () => {} };
  function historyEntry(snapshot, kind, date) {
    const line = createElement('div', 'historyrow historyEntry');
    const entries = GAME_ORDER.map((game) => {
      const data = snapshot.games?.[game];
      const items = displayProgress(game, data, kind);
      return {
        game,
        items: items.length ? items : [{ label: 'Progress', value: null }],
        error: data?.error,
        missing: !data,
      };
    });
    // Share row heights across games so labels and values stay aligned.
    const tracks = Math.max(...entries.map((entry) => entry.items.length)) * 2;
    line.style.setProperty('--history-lines', String(tracks));
    line.append(createElement('span', 'historyDate', date));
    for (const { game, items, error, missing } of entries) {
      const cell = createElement('div', `historyCell game-${game}`);
      cell.append(createElement('h4', 'historyGameName', GAME_NAMES[game]));
      for (const item of items) {
        const label = createElement('span', 'historyMetricLabel', metricLabel(game, item.label));
        if (item === items[0] && snapshot.games?.[game]?.stale)
          label.append(
            createElement(
              'span',
              'error',
              ` · Saved progress from ${new Date(snapshot.games[game].observedAt).toLocaleString()}; refresh failed.`,
            ),
          );
        cell.append(label);
        const reward =
          'rewardClaimed' in item
            ? item.rewardClaimed === true
              ? ' · ✓ Claimed'
              : item.rewardClaimed === null
                ? ' · Reward unknown'
                : ' · Unclaimed'
            : '';
        cell.append(
          createElement(
            'strong',
            'historyMetricValue',
            `${missing ? 'No record' : error ? 'Error' : progressText(item)}${reward}`,
          ),
        );
      }
      line.append(cell);
    }
    return line;
  }
  let lastLoadedSignature = null;
  let historyLoadSequence = 0;
  let historyProfiles = [];
  let historyActiveProfile = '';
  let historyProfile = readStoredJSON('tracker-history-profile', '');
  let historyAccountSignature = '';
  const historyRequests = { daily: 0, weekly: 0 };
  function renderHistoryAccounts() {
    if (!historyProfiles.some((profile) => profile.id === historyProfile))
      historyProfile = historyActiveProfile || historyProfiles[0]?.id || '';
    const signature = JSON.stringify([historyProfiles, historyProfile]);
    if (signature === historyAccountSignature) return;
    historyAccountSignature = signature;
    const controls = getElement('historyAccounts');
    const label = createElement('label', 'historyAccountPicker');
    const select = createElement('select');
    select.setAttribute('aria-label', 'History account');
    for (const profile of historyProfiles) {
      const option = createElement('option', '', profile.name);
      option.value = profile.id;
      select.append(option);
    }
    if (!historyProfiles.length) {
      const option = createElement('option', '', 'No saved profiles');
      option.value = '';
      select.append(option);
    }
    select.value = historyProfile;
    select.disabled = !historyProfiles.length;
    select.addEventListener('change', () => {
      historyProfile = select.value;
      writeStoredJSON('tracker-history-profile', historyProfile);
      historyPages.daily.page = historyPages.weekly.page = 0;
      void loadHistoryPages();
    });
    label.append(select);
    controls.replaceChildren(label);
  }
  const mobileHistory = window.matchMedia('(max-width:700px)').matches;
  const historyPages = {
    daily: { page: 0, size: mobileHistory ? '1' : '10' },
    weekly: { page: 0, size: mobileHistory ? '1' : '3' },
  };
  function renderHistoryPage(kind, result, containerId) {
    const prefix = kind === 'daily' ? 'historyDaily' : 'historyWeekly';
    const state = historyPages[kind];
    getElement(prefix + 'Size').value = state.size;
    const { rows: visible, total, pages: pageCount, page, pageSize: size } = result;
    state.page = page;
    const offset = page * size;
    const container = getElement(containerId);
    container.replaceChildren();
    const header = createElement('div', 'historyrow head');
    for (const text of [
      kind === 'daily' ? 'Date' : 'Week of',
      'Genshin',
      'Star Rail',
      'ZZZ',
      'Endfield',
    ])
      header.append(createElement('span', '', text));
    container.append(header);
    if (!total)
      container.append(
        createElement(
          'p',
          'historyEmpty',
          'No history for this profile. Refresh its connections to link existing game history.',
        ),
      );
    for (const { snapshot, date } of visible) {
      let label = date;
      if (kind === 'weekly') {
        const start = new Date(`${date}T12:00:00`);
        const end = new Date(start);
        end.setDate(end.getDate() + 7);
        const format = (value) =>
          value.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
        label = `${format(start)} – ${format(end)}`;
      }
      container.append(historyEntry(snapshot, kind, label));
    }
    const status = `Page ${state.page + 1} of ${pageCount}`;
    getElement(prefix + 'Status').textContent = status;
    getElement(prefix + 'BottomStatus').textContent = status;
    getElement(prefix + 'Range').textContent = total
      ? `${offset + 1}–${Math.min(offset + size, total)} of ${total} ${kind === 'daily' ? 'days' : 'weeks'}`
      : 'No entries';
    for (const suffix of ['Prev', 'BottomPrev'])
      getElement(prefix + suffix).disabled = state.page === 0;
    for (const suffix of ['Next', 'BottomNext'])
      getElement(prefix + suffix).disabled = state.page >= pageCount - 1;
    getElement(prefix + 'Bottom').hidden = pageCount <= 1;
  }
  async function loadHistoryPage(kind) {
    if (!enabled) return;
    const sequence = ++historyRequests[kind];
    const containerId = kind === 'daily' ? 'history' : 'weeklyHistory';
    const state = historyPages[kind];
    const params = new URLSearchParams({
      kind,
      page: state.page,
      size: state.size,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC',
    });
    params.set('profile', historyProfile);
    getElement(containerId).setAttribute('aria-busy', 'true');
    try {
      const result = await requestJson(`/api/history?${params}`);
      // Apply only the latest request for this daily or weekly table.
      if (sequence !== historyRequests[kind]) return false;
      renderHistoryPage(kind, result, containerId);
      return true;
    } catch (error) {
      if (sequence === historyRequests[kind])
        showNotice(`Could not load history: ${error.message}`);
      return false;
    } finally {
      if (sequence === historyRequests[kind])
        getElement(containerId).setAttribute('aria-busy', 'false');
    }
  }
  async function loadHistoryPages() {
    const results = await Promise.all(['daily', 'weekly'].map(loadHistoryPage));
    if (!results.every(Boolean)) lastLoadedSignature = null;
    return results.every(Boolean);
  }
  async function loadHistory(snapshot, profiles) {
    if (!enabled) return;
    // Poll history on new snapshots, local day/zone changes, and hourly for retention expiry.
    const signature = JSON.stringify([
      snapshot,
      profiles,
      localDateKey(new Date(Date.now())),
      Intl.DateTimeFormat().resolvedOptions().timeZone,
      Math.floor(Date.now() / 3600000),
    ]);
    if (signature === lastLoadedSignature) return;
    const sequence = ++historyLoadSequence;
    const result = await requestJson('/api/history/accounts');
    if (sequence !== historyLoadSequence) return;
    historyProfiles = result.profiles || [];
    historyActiveProfile = result.activeProfileId || '';
    renderHistoryAccounts();
    if ((await loadHistoryPages()) && sequence === historyLoadSequence)
      lastLoadedSignature = signature;
  }
  for (const kind of ['daily', 'weekly']) {
    const prefix = kind === 'daily' ? 'historyDaily' : 'historyWeekly';
    getElement(prefix + 'Size').addEventListener('change', (event) => {
      historyPages[kind].size = event.target.value;
      historyPages[kind].page = 0;
      void loadHistoryPage(kind);
    });
    for (const [suffix, direction] of [
      ['Prev', -1],
      ['Next', 1],
      ['BottomPrev', -1],
      ['BottomNext', 1],
    ]) {
      getElement(prefix + suffix).addEventListener('click', () => {
        historyPages[kind].page += direction;
        void loadHistoryPage(kind);
        getElement(prefix + 'Controls').scrollIntoView({ behavior: 'smooth', block: 'start' });
      });
    }
  }

  return { load: loadHistory };
}
