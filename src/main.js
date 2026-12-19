// Access Tauri global APIs provided by contextIsolation / webview
const tauri = typeof window !== 'undefined' ? window.__TAURI__ : undefined;
const invoke = tauri?.core?.invoke;
const listen = tauri?.event?.listen;
const { Menu, MenuItem } = tauri?.menu || {};

let btcDecimals = 0;

function formatNumber(num) {
  if (num === null || num === undefined || isNaN(num)) return '---';
  return new Intl.NumberFormat('en-US').format(num);
}

function formatSatPerUsd(satPerUsd) {
  if (satPerUsd === null || satPerUsd === undefined || isNaN(satPerUsd) || satPerUsd <= 0) {
    return '--- sat/USD';
  }
  return `${formatNumber(Math.round(satPerUsd))} sat/USD`;
}

function formatCurrency(num, decimals = btcDecimals) {
  if (num === null || num === undefined || isNaN(num) || num <= 0) return '$---';
  const clampedDecimals = Math.min(2, Math.max(0, Number(decimals) || 0));
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: clampedDecimals,
    maximumFractionDigits: clampedDecimals,
  }).format(num);
}

function updateUI(state) {
  if (!state) return;

  const satUsdElem = document.getElementById('sat-usd-value');
  const btcPriceElem = document.getElementById('btc-price-value');
  const statusDot = document.getElementById('status-dot');
  const widgetRoot = document.getElementById('widget-root');

  const { sat_per_usd, btc_usd_price, status } = state;

  satUsdElem.textContent = formatSatPerUsd(sat_per_usd);
  btcPriceElem.textContent = formatCurrency(btc_usd_price, btcDecimals);

  // Update status classes
  widgetRoot.classList.remove('stale', 'error');
  statusDot.classList.remove('stale', 'error');

  if (status === 'stale') {
    widgetRoot.classList.add('stale');
    statusDot.classList.add('stale');
    statusDot.title = 'Status: Stale (> 8 mins without update)';
  } else if (status === 'error') {
    widgetRoot.classList.add('error');
    statusDot.classList.add('error');
    statusDot.title = 'Status: Error (Failed to fetch price)';
  } else {
    statusDot.title = 'Status: OK';
  }
}

// Attach Context Menu for right-click on widget
async function setupContextMenu() {
  if (!Menu || !MenuItem) return;

  try {
    const refreshItem = await MenuItem.new({
      text: 'Refresh now',
      action: async () => {
        try {
          const newState = await invoke('refresh_price');
          updateUI(newState);
        } catch (err) {
          console.error('Refresh error:', err);
        }
      },
    });

    const hideItem = await MenuItem.new({
      text: 'Hide widget',
      action: async () => {
        const { getCurrentWindow } = tauri.window;
        await getCurrentWindow().hide();
      },
    });

    const contextMenu = await Menu.new({
      items: [refreshItem, hideItem],
    });

    window.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      contextMenu.popup();
    });
  } catch (e) {
    console.warn('Context menu setup fallback:', e);
  }
}

async function init() {
  if (!invoke) return;

  // 1. Fetch compile-time decimal precision and initial state
  try {
    const [decimals, initialState] = await Promise.all([
      invoke('get_btc_decimals').catch(() => 0),
      invoke('get_widget_state'),
    ]);
    btcDecimals = Math.min(2, Math.max(0, Number(decimals) || 0));
    updateUI(initialState);
  } catch (e) {
    console.error('Failed to get initial state:', e);
  }

  // 2. Listen for backend push events
  if (listen) {
    try {
      await listen('widget_state_updated', (event) => {
        updateUI(event.payload);
      });
    } catch (e) {
      console.error('Failed to register event listener:', e);
    }
  }

  // 3. Setup right-click context menu
  await setupContextMenu();
}

if (typeof document !== 'undefined') {
  document.addEventListener('DOMContentLoaded', init);
}

if (typeof module !== 'undefined' && module.exports) {
  module.exports = { formatNumber, formatSatPerUsd, formatCurrency, updateUI, setupContextMenu };
}
