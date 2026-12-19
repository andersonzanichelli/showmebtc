//! showmebtc - Cross-platform Bitcoin & sat/USD desktop widget backend

use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State,
};
use tokio::sync::Mutex;

/// Polling configuration constants
const POLL_INTERVAL_SECS: u64 = 300; // 5 minutes
const HTTP_TIMEOUT_SECS: u64 = 5;
const STALE_THRESHOLD_SECS: u64 = 480; // 8 minutes
const ERROR_THRESHOLD_SECS: u64 = 1800; // 30 minutes

/// Decimals configuration constant (0 for integer BTC price formatting, max 2)
pub const BTC_DECIMALS: u32 = 0;

/// Returns configured BTC/USD decimal precision clamped to 0..=2
pub const fn btc_decimals_clamped() -> u32 {
    if BTC_DECIMALS > 2 {
        2
    } else {
        BTC_DECIMALS
    }
}

/// Public API endpoints
const MEMPOOL_API_URL: &str = "https://mempool.space/api/v1/prices";
const COINBASE_API_URL: &str = "https://api.coinbase.com/v2/prices/BTC-USD/spot";
const USER_AGENT: &str = "showmebtc-widget/0.1.0 (Desktop Widget)";

#[derive(Debug, Clone)]
pub struct PricePollerConfig {
    pub mempool_url: String,
    pub coinbase_url: String,
    pub timeout: Duration,
    pub user_agent: String,
}

impl Default for PricePollerConfig {
    fn default() -> Self {
        Self {
            mempool_url: MEMPOOL_API_URL.to_string(),
            coinbase_url: COINBASE_API_URL.to_string(),
            timeout: Duration::from_secs(HTTP_TIMEOUT_SECS),
            user_agent: USER_AGENT.to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PriceFetcher {
    client: Client,
    config: PricePollerConfig,
}

impl Default for PriceFetcher {
    fn default() -> Self {
        Self::new(PricePollerConfig::default())
    }
}

impl PriceFetcher {
    pub fn new(config: PricePollerConfig) -> Self {
        let client = Client::builder()
            .timeout(config.timeout)
            .user_agent(config.user_agent.clone())
            .build()
            .unwrap_or_default();
        Self { client, config }
    }

    /// Fetch BTC price with fallback strategy (Mempool -> Coinbase)
    pub async fn fetch_btc_price(&self) -> Result<f64, String> {
        // Attempt 1: Mempool.space
        if let Ok(res) = self.client.get(&self.config.mempool_url).send().await {
            if res.status().is_success() {
                if let Ok(data) = res.json::<MempoolResponse>().await {
                    if let Some(usd) = data.usd {
                        if usd.is_finite() && usd > 0.0 {
                            return Ok(usd);
                        }
                    }
                }
            }
        }

        // Attempt 2: Coinbase fallback
        if let Ok(res) = self.client.get(&self.config.coinbase_url).send().await {
            if res.status().is_success() {
                if let Ok(data) = res.json::<CoinbaseResponse>().await {
                    if let Ok(usd) = data.data.amount.parse::<f64>() {
                        if usd.is_finite() && usd > 0.0 {
                            return Ok(usd);
                        }
                    }
                }
            }
        }

        Err("Failed to fetch price from all providers".to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum WidgetStatus {
    Ok,
    Stale,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetState {
    pub sat_per_usd: u64,
    pub btc_usd_price: f64,
    pub last_updated_unix: u64,
    pub status: WidgetStatus,
}

impl Default for WidgetState {
    fn default() -> Self {
        Self {
            sat_per_usd: 0,
            btc_usd_price: 0.0,
            last_updated_unix: 0,
            status: WidgetStatus::Error,
        }
    }
}

pub struct AppState(pub Arc<Mutex<WidgetState>>);

#[derive(Deserialize)]
struct MempoolResponse {
    #[serde(rename = "USD")]
    usd: Option<f64>,
}

#[derive(Deserialize)]
struct CoinbaseData {
    amount: String,
}

#[derive(Deserialize)]
struct CoinbaseResponse {
    data: CoinbaseData,
}

/// Helper to get current UNIX timestamp in seconds
fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Calculate sat/USD rate: round(100,000,000 / btc_usd_price)
pub fn calculate_sat_per_usd(btc_price: f64) -> u64 {
    if !btc_price.is_finite() || btc_price <= 0.0 {
        return 0;
    }
    (100_000_000.0 / btc_price).round() as u64
}

/// Insert US thousands separators into an integer string
fn format_with_commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Format Sat/USD Rate as `<integer with commas> sat/USD`
pub fn format_sat_per_usd(sat_per_usd: u64) -> String {
    if sat_per_usd == 0 {
        return "--- sat/USD".to_string();
    }
    format!("{} sat/USD", format_with_commas(sat_per_usd))
}

/// Format Bitcoin Price (BTC/USD) with `$`, thousands separator, and `0..=2` decimal precision
pub fn format_btc_usd_price(btc_usd_price: f64, decimals: u32) -> String {
    if !btc_usd_price.is_finite() || btc_usd_price <= 0.0 {
        return "$---".to_string();
    }
    let precision = decimals.min(2) as usize;
    let factor = 10f64.powi(precision as i32);
    let rounded = (btc_usd_price * factor).round() / factor;
    let formatted = format!("{:.*}", precision, rounded);
    if let Some((int_part, frac_part)) = formatted.split_once('.') {
        let int_val: u64 = int_part.parse().unwrap_or(0);
        format!("${}.{}", format_with_commas(int_val), frac_part)
    } else {
        let int_val: u64 = formatted.parse().unwrap_or(0);
        format!("${}", format_with_commas(int_val))
    }
}

/// Fetch BTC price using default configuration and update state with injectable clock
pub async fn update_widget_state(
    fetcher: &PriceFetcher,
    state_mutex: &Arc<Mutex<WidgetState>>,
    current_time: u64,
) -> WidgetState {
    let fetch_result = fetcher.fetch_btc_price().await;
    let mut state = state_mutex.lock().await;

    match fetch_result {
        Ok(price) => {
            state.btc_usd_price = price;
            state.sat_per_usd = calculate_sat_per_usd(price);
            state.last_updated_unix = current_time;
            state.status = WidgetStatus::Ok;
        }
        Err(_) => {
            // Update status based on elapsed time since last valid fetch
            if state.last_updated_unix == 0 {
                state.status = WidgetStatus::Error;
            } else {
                let elapsed = current_time.saturating_sub(state.last_updated_unix);
                if elapsed > ERROR_THRESHOLD_SECS {
                    state.status = WidgetStatus::Error;
                } else if elapsed > STALE_THRESHOLD_SECS {
                    state.status = WidgetStatus::Stale;
                }
            }
        }
    }

    state.clone()
}

/// Trigger an immediate fetch cycle and emit updated state
pub async fn update_price_once(app_handle: &AppHandle, state_mutex: &Arc<Mutex<WidgetState>>) {
    let fetcher = PriceFetcher::default();
    let updated = update_widget_state(&fetcher, state_mutex, now_unix()).await;
    let _ = app_handle.emit("widget_state_updated", &updated);
}

/// Command to get current widget state on startup
#[tauri::command]
async fn get_widget_state(state: State<'_, AppState>) -> Result<WidgetState, String> {
    let current_state = state.0.lock().await;
    Ok(current_state.clone())
}

/// Command to force an immediate refresh
#[tauri::command]
async fn refresh_price(app_handle: AppHandle, state: State<'_, AppState>) -> Result<WidgetState, String> {
    update_price_once(&app_handle, &state.0).await;
    let current_state = state.0.lock().await;
    Ok(current_state.clone())
}

/// Command to get compile-time BTC/USD decimal precision (0..=2)
#[tauri::command]
fn get_btc_decimals() -> u32 {
    btc_decimals_clamped()
}

fn main() {
    let widget_state = Arc::new(Mutex::new(WidgetState::default()));
    let widget_state_clone = Arc::clone(&widget_state);

    tauri::Builder::default()
        .manage(AppState(widget_state))
        .setup(move |app| {
            let handle = app.handle().clone();
            let state_ref = Arc::clone(&widget_state_clone);

            // Spawn async polling loop
            tauri::async_runtime::spawn(async move {
                // Immediate initial fetch on launch
                update_price_once(&handle, &state_ref).await;

                let mut interval = tokio::time::interval(Duration::from_secs(POLL_INTERVAL_SECS));
                interval.tick().await; // consume initial t=0 tick
                loop {
                    interval.tick().await;
                    update_price_once(&handle, &state_ref).await;
                }
            });

            // Build Tray Menu
            let refresh_i = MenuItem::with_id(app, "refresh", "Refresh now", true, None::<&str>)?;
            let toggle_i = MenuItem::with_id(app, "toggle", "Show/Hide", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&refresh_i, &toggle_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "refresh" => {
                        let state = app.state::<AppState>();
                        let state_arc = Arc::clone(&state.0);
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            update_price_once(&handle, &state_arc).await;
                        });
                    }
                    "toggle" => {
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _tray = tray_builder.build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_widget_state,
            refresh_price,
            get_btc_decimals
        ])
        .run(tauri::generate_context!())
        .expect("error while running showmebtc application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_sat_per_usd_rounding() {
        assert_eq!(calculate_sat_per_usd(89050.0), 1123);
        assert_eq!(calculate_sat_per_usd(100000.0), 1000);
        assert_eq!(calculate_sat_per_usd(89000.0), 1124); // 1123.5955 -> 1124
        assert_eq!(calculate_sat_per_usd(0.0), 0);
        assert_eq!(calculate_sat_per_usd(-50.0), 0);
        assert_eq!(calculate_sat_per_usd(f64::NAN), 0);
    }

    #[test]
    fn test_format_sat_per_usd() {
        assert_eq!(format_sat_per_usd(1123), "1,123 sat/USD");
        assert_eq!(format_sat_per_usd(999), "999 sat/USD");
        assert_eq!(format_sat_per_usd(1_000_000), "1,000,000 sat/USD");
        assert_eq!(format_sat_per_usd(0), "--- sat/USD");
    }

    #[test]
    fn test_format_btc_usd_price() {
        assert_eq!(format_btc_usd_price(89050.0, 0), "$89,050");
        assert_eq!(format_btc_usd_price(89050.456, 0), "$89,050");
        assert_eq!(format_btc_usd_price(89050.456, 1), "$89,050.5");
        assert_eq!(format_btc_usd_price(89050.456, 2), "$89,050.46");
        assert_eq!(format_btc_usd_price(89050.456, 5), "$89,050.46"); // clamped to max 2
        assert_eq!(format_btc_usd_price(0.0, 0), "$---");
        assert_eq!(format_btc_usd_price(-1.0, 2), "$---");
    }

    #[test]
    fn test_btc_decimals_clamped() {
        assert!(btc_decimals_clamped() <= 2);
    }

    #[derive(Clone)]
    enum MockBehavior {
        Json(u16, String),
        Delay(Duration, u16, String),
    }

    async fn spawn_mock_server(
        behavior: Arc<Mutex<MockBehavior>>,
        captured_user_agent: Arc<Mutex<Option<String>>>,
    ) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let behavior = Arc::clone(&behavior);
                let captured_ua = Arc::clone(&captured_user_agent);
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    for line in req.lines() {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.eq_ignore_ascii_case("user-agent") {
                                *captured_ua.lock().await = Some(v.trim().to_string());
                            }
                        }
                    }

                    let current = behavior.lock().await.clone();
                    let (status, body) = match current {
                        MockBehavior::Json(status, body) => (status, body),
                        MockBehavior::Delay(dur, status, body) => {
                            tokio::time::sleep(dur).await;
                            (status, body)
                        }
                    };

                    let status_text = if status == 200 { "OK" } else { "Error" };
                    let resp = format!(
                        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        status,
                        status_text,
                        body.len(),
                        body
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        format!("http://{}", addr)
    }

    #[tokio::test]
    async fn test_primary_mempool_success_and_user_agent() {
        let mempool_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            200,
            r#"{"USD":89050.0}"#.to_string(),
        )));
        let coinbase_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            500,
            r#"{"error":"unused"}"#.to_string(),
        )));
        let mempool_ua = Arc::new(Mutex::new(None));
        let coinbase_ua = Arc::new(Mutex::new(None));

        let mempool_url = spawn_mock_server(mempool_behavior, Arc::clone(&mempool_ua)).await;
        let coinbase_url = spawn_mock_server(coinbase_behavior, coinbase_ua).await;

        let fetcher = PriceFetcher::new(PricePollerConfig {
            mempool_url,
            coinbase_url,
            timeout: Duration::from_secs(2),
            user_agent: USER_AGENT.to_string(),
        });

        let state = Arc::new(Mutex::new(WidgetState::default()));
        let updated = update_widget_state(&fetcher, &state, 1000).await;

        assert_eq!(updated.status, WidgetStatus::Ok);
        assert_eq!(updated.btc_usd_price, 89050.0);
        assert_eq!(updated.sat_per_usd, 1123);
        assert_eq!(updated.last_updated_unix, 1000);
        assert_eq!(
            mempool_ua.lock().await.as_deref(),
            Some(USER_AGENT)
        );
    }

    #[tokio::test]
    async fn test_primary_failure_and_timeout_fallback_to_coinbase() {
        let mempool_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            500,
            r#"{"error":"down"}"#.to_string(),
        )));
        let coinbase_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            200,
            r#"{"data":{"amount":"90000.00"}}"#.to_string(),
        )));
        let mempool_url =
            spawn_mock_server(Arc::clone(&mempool_behavior), Arc::new(Mutex::new(None))).await;
        let coinbase_url =
            spawn_mock_server(coinbase_behavior, Arc::new(Mutex::new(None))).await;

        let fetcher = PriceFetcher::new(PricePollerConfig {
            mempool_url,
            coinbase_url,
            timeout: Duration::from_millis(150),
            user_agent: USER_AGENT.to_string(),
        });

        let state = Arc::new(Mutex::new(WidgetState::default()));
        let updated = update_widget_state(&fetcher, &state, 2000).await;
        assert_eq!(updated.status, WidgetStatus::Ok);
        assert_eq!(updated.btc_usd_price, 90000.0);
        assert_eq!(updated.sat_per_usd, 1111);

        // Now test timeout on primary -> immediate fallback to Coinbase
        *mempool_behavior.lock().await = MockBehavior::Delay(
            Duration::from_millis(400),
            200,
            r#"{"USD":88000.0}"#.to_string(),
        );
        let updated_timeout = update_widget_state(&fetcher, &state, 2300).await;
        assert_eq!(updated_timeout.status, WidgetStatus::Ok);
        assert_eq!(updated_timeout.btc_usd_price, 90000.0);
        assert_eq!(updated_timeout.last_updated_unix, 2300);
    }

    #[tokio::test]
    async fn test_cold_start_failure_and_state_transitions_and_recovery() {
        let mempool_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            500,
            r#"{"error":"down"}"#.to_string(),
        )));
        let coinbase_behavior = Arc::new(Mutex::new(MockBehavior::Json(
            200,
            r#"invalid json"#.to_string(),
        )));

        let mempool_url =
            spawn_mock_server(Arc::clone(&mempool_behavior), Arc::new(Mutex::new(None))).await;
        let coinbase_url =
            spawn_mock_server(Arc::clone(&coinbase_behavior), Arc::new(Mutex::new(None))).await;

        let fetcher = PriceFetcher::new(PricePollerConfig {
            mempool_url,
            coinbase_url,
            timeout: Duration::from_secs(2),
            user_agent: USER_AGENT.to_string(),
        });

        let state = Arc::new(Mutex::new(WidgetState::default()));

        // 1. Cold-start failure -> Error with zeroed values
        let s1 = update_widget_state(&fetcher, &state, 1000).await;
        assert_eq!(s1.status, WidgetStatus::Error);
        assert_eq!(s1.btc_usd_price, 0.0);
        assert_eq!(s1.sat_per_usd, 0);
        assert_eq!(s1.last_updated_unix, 0);

        // 2. Initial success -> Ok
        *mempool_behavior.lock().await =
            MockBehavior::Json(200, r#"{"USD":89050.0}"#.to_string());
        let s2 = update_widget_state(&fetcher, &state, 1000).await;
        assert_eq!(s2.status, WidgetStatus::Ok);
        assert_eq!(s2.btc_usd_price, 89050.0);
        assert_eq!(s2.sat_per_usd, 1123);
        assert_eq!(s2.last_updated_unix, 1000);

        // 3. Failure within 480s (<= 8m) -> remains Ok, preserves cached values
        *mempool_behavior.lock().await = MockBehavior::Json(500, "{}".to_string());
        let s3 = update_widget_state(&fetcher, &state, 1480).await;
        assert_eq!(s3.status, WidgetStatus::Ok);
        assert_eq!(s3.btc_usd_price, 89050.0);
        assert_eq!(s3.sat_per_usd, 1123);
        assert_eq!(s3.last_updated_unix, 1000);

        // 4. Failure after 480s (481s) -> Stale, preserves cached values
        let s4 = update_widget_state(&fetcher, &state, 1481).await;
        assert_eq!(s4.status, WidgetStatus::Stale);
        assert_eq!(s4.btc_usd_price, 89050.0);
        assert_eq!(s4.sat_per_usd, 1123);
        assert_eq!(s4.last_updated_unix, 1000);

        // 5. Failure at exactly 1800s -> still Stale, preserves cached values
        let s5 = update_widget_state(&fetcher, &state, 2800).await;
        assert_eq!(s5.status, WidgetStatus::Stale);
        assert_eq!(s5.btc_usd_price, 89050.0);
        assert_eq!(s5.sat_per_usd, 1123);

        // 6. Failure after 1800s (1801s) -> Error, preserves cached values
        let s6 = update_widget_state(&fetcher, &state, 2801).await;
        assert_eq!(s6.status, WidgetStatus::Error);
        assert_eq!(s6.btc_usd_price, 89050.0);
        assert_eq!(s6.sat_per_usd, 1123);
        assert_eq!(s6.last_updated_unix, 1000);

        // 7. Subsequent success -> recovers to Ok with updated values
        *coinbase_behavior.lock().await =
            MockBehavior::Json(200, r#"{"data":{"amount":"95000.0"}}"#.to_string());
        let s7 = update_widget_state(&fetcher, &state, 3000).await;
        assert_eq!(s7.status, WidgetStatus::Ok);
        assert_eq!(s7.btc_usd_price, 95000.0);
        assert_eq!(s7.sat_per_usd, 1053);
        assert_eq!(s7.last_updated_unix, 3000);
    }
}
