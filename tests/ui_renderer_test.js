// Automated UI renderer test for src/main.js (runs under Node.js or GJS)

function makeClassList() {
  const classes = new Set();
  return {
    add(...names) {
      for (const n of names) classes.add(n);
    },
    remove(...names) {
      for (const n of names) classes.delete(n);
    },
    contains(name) {
      return classes.has(name);
    },
  };
}

function makeElement() {
  return {
    textContent: '',
    title: '',
    classList: makeClassList(),
  };
}

function assertEqual(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(`Assertion failed (${label}): expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
  }
}

function assertTrue(cond, label) {
  if (!cond) {
    throw new Error(`Assertion failed (${label}): expected true`);
  }
}

function loadMainJs(windowObj) {
  if (typeof require === 'function') {
    if (windowObj !== undefined) {
      global.window = windowObj;
    }
    const resolved = require.resolve('../src/main.js');
    delete require.cache[resolved];
    return require(resolved);
  }
  // GJS fallback
  const GLib = imports.gi.GLib;
  const [ok, bytes] = GLib.file_get_contents('src/main.js');
  if (!ok) throw new Error('Failed to read src/main.js');
  const code = new TextDecoder().decode(bytes);
  const mod = { exports: {} };
  const fn = new Function('module', 'exports', 'document', 'window', code);
  fn(mod, mod.exports, globalThis.document, windowObj);
  return mod.exports;
}

const elements = {
  'sat-usd-value': makeElement(),
  'btc-price-value': makeElement(),
  'status-dot': makeElement(),
  'widget-root': makeElement(),
};

globalThis.document = {
  getElementById(id) {
    return elements[id] || null;
  },
  addEventListener() {},
};

const { formatSatPerUsd, formatCurrency, updateUI, setupContextMenu } = loadMainJs();

// 1. Verify formatting helpers
assertEqual(formatSatPerUsd(1123), '1,123 sat/USD', 'formatSatPerUsd positive');
assertEqual(formatSatPerUsd(0), '--- sat/USD', 'formatSatPerUsd zero');
assertEqual(formatCurrency(89050, 0), '$89,050', 'formatCurrency 0 decimals');
assertEqual(formatCurrency(89050.456, 1), '$89,050.5', 'formatCurrency 1 decimal');
assertEqual(formatCurrency(89050.456, 2), '$89,050.46', 'formatCurrency 2 decimals');
assertEqual(formatCurrency(0, 0), '$---', 'formatCurrency zero');

// 2. Verify OK state rendering
updateUI({ sat_per_usd: 1123, btc_usd_price: 89050, status: 'ok' });
assertEqual(elements['sat-usd-value'].textContent, '1,123 sat/USD', 'ok sat/USD');
assertEqual(elements['btc-price-value'].textContent, '$89,050', 'ok BTC/USD');
assertTrue(!elements['widget-root'].classList.contains('stale'), 'ok root not stale');
assertTrue(!elements['widget-root'].classList.contains('error'), 'ok root not error');
assertTrue(!elements['status-dot'].classList.contains('stale'), 'ok dot not stale');
assertTrue(!elements['status-dot'].classList.contains('error'), 'ok dot not error');
assertEqual(elements['status-dot'].title, 'Status: OK', 'ok tooltip');

// 3. Verify Stale state preserves cached values and applies stale CSS classes
updateUI({ sat_per_usd: 1123, btc_usd_price: 89050, status: 'stale' });
assertEqual(elements['sat-usd-value'].textContent, '1,123 sat/USD', 'stale cached sat/USD');
assertEqual(elements['btc-price-value'].textContent, '$89,050', 'stale cached BTC/USD');
assertTrue(elements['widget-root'].classList.contains('stale'), 'stale root class');
assertTrue(!elements['widget-root'].classList.contains('error'), 'stale root not error');
assertTrue(elements['status-dot'].classList.contains('stale'), 'stale dot class');
assertTrue(elements['status-dot'].title.includes('Stale'), 'stale tooltip');

// 4. Verify Error state after >30m preserves cached values and applies error CSS classes
updateUI({ sat_per_usd: 1123, btc_usd_price: 89050, status: 'error' });
assertEqual(elements['sat-usd-value'].textContent, '1,123 sat/USD', 'error cached sat/USD');
assertEqual(elements['btc-price-value'].textContent, '$89,050', 'error cached BTC/USD');
assertTrue(elements['widget-root'].classList.contains('error'), 'error root class');
assertTrue(!elements['widget-root'].classList.contains('stale'), 'error root not stale');
assertTrue(elements['status-dot'].classList.contains('error'), 'error dot class');
assertTrue(elements['status-dot'].title.includes('Error'), 'error tooltip');

// 5. Verify cold-start Error state renders --- placeholders
updateUI({ sat_per_usd: 0, btc_usd_price: 0, status: 'error' });
assertEqual(elements['sat-usd-value'].textContent, '--- sat/USD', 'cold-start sat/USD');
assertEqual(elements['btc-price-value'].textContent, '$---', 'cold-start BTC/USD');
assertTrue(elements['widget-root'].classList.contains('error'), 'cold-start error root class');
assertTrue(elements['status-dot'].classList.contains('error'), 'cold-start error dot class');

// 6. Verify recovery back to OK clears stale/error classes
updateUI({ sat_per_usd: 1053, btc_usd_price: 95000, status: 'ok' });
assertEqual(elements['sat-usd-value'].textContent, '1,053 sat/USD', 'recovery sat/USD');
assertEqual(elements['btc-price-value'].textContent, '$95,000', 'recovery BTC/USD');
assertTrue(!elements['widget-root'].classList.contains('stale'), 'recovery root not stale');
assertTrue(!elements['widget-root'].classList.contains('error'), 'recovery root not error');
assertTrue(!elements['status-dot'].classList.contains('stale'), 'recovery dot not stale');
assertTrue(!elements['status-dot'].classList.contains('error'), 'recovery dot not error');

// 7. Verify setupContextMenu registers "Refresh now" and "Hide widget"
(async () => {
  const createdItems = [];
  let popupCalled = false;
  let hideCalled = false;
  let refreshInvoked = false;
  const listeners = {};

  const mockWindow = {
    addEventListener(type, handler) {
      listeners[type] = handler;
    },
    __TAURI__: {
      core: {
        async invoke(cmd) {
          if (cmd === 'refresh_price') {
            refreshInvoked = true;
            return { sat_per_usd: 1000, btc_usd_price: 100000, status: 'ok' };
          }
          return null;
        },
      },
      menu: {
        MenuItem: {
          async new(opts) {
            createdItems.push(opts);
            return opts;
          },
        },
        Menu: {
          async new(opts) {
            return {
              items: opts.items,
              popup() {
                popupCalled = true;
              },
            };
          },
        },
      },
      window: {
        getCurrentWindow() {
          return {
            async hide() {
              hideCalled = true;
            },
          };
        },
      },
    },
  };

  const modWithTauri = loadMainJs(mockWindow);
  await modWithTauri.setupContextMenu();

  assertEqual(createdItems.length, 2, 'context menu item count');
  assertEqual(createdItems[0].text, 'Refresh now', 'first item text');
  assertEqual(createdItems[1].text, 'Hide widget', 'second item text');
  assertTrue(typeof listeners.contextmenu === 'function', 'contextmenu listener registered');

  let defaultPrevented = false;
  listeners.contextmenu({
    preventDefault() {
      defaultPrevented = true;
    },
  });
  assertTrue(defaultPrevented, 'contextmenu prevents default');
  assertTrue(popupCalled, 'contextmenu calls popup');

  await createdItems[0].action();
  assertTrue(refreshInvoked, 'Refresh now invokes refresh_price');
  assertEqual(elements['sat-usd-value'].textContent, '1,000 sat/USD', 'Refresh now updates sat/USD');
  assertEqual(elements['btc-price-value'].textContent, '$100,000', 'Refresh now updates BTC/USD');

  await createdItems[1].action();
  assertTrue(hideCalled, 'Hide widget calls getCurrentWindow().hide()');

  if (typeof print === 'function') {
    print('UI renderer tests passed (7/7 assertion groups)');
  } else {
    console.log('UI renderer tests passed (7/7 assertion groups)');
  }
})().catch((err) => {
  const msg = (err && err.message ? err.message + '\n' : '') + (err && err.stack ? err.stack : String(err));
  if (typeof printerr === 'function') {
    printerr(msg);
  } else {
    console.error(msg);
  }
  if (typeof imports !== 'undefined') {
    imports.system.exit(1);
  } else {
    process.exit(1);
  }
});
