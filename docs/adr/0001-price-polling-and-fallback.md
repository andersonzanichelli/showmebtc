# Direct HTTP Polling with Fallback across Mempool and Coinbase

We need a lightweight, resilient background price fetcher for BTC/USD without requiring user API keys.

## Decision

We fetch BTC spot price in USD directly in the Rust backend using `reqwest` and `tokio`. We poll every 300 seconds (5 minutes) with a fallback strategy:
1. Primary API: Mempool.space (`https://mempool.space/api/v1/prices`)
2. Fallback API: Coinbase (`https://api.coinbase.com/v2/prices/BTC-USD/spot`)

If primary fails or times out (5 seconds), fallback is queried immediately.

State management rules:
- **`ok`**: Fresh data fetched within the last 8 minutes (480s).
- **`stale`**: Unsuccessful updates for between 8 minutes and 30 minutes. Cached data is preserved and displayed with a visual stale indicator.
- **`error`**: Continuous fetch failure exceeding 30 minutes, or initial launch fetch failure with no cached data available.

## Considered Options

- **CoinGecko**: Rejected due to strict public IP rate limiting on unauthenticated calls.
- **Kraken**: Viable alternative, but Mempool + Coinbase provides lightweight JSON payload and reliable uptime without API key requirements.
