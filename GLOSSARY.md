# showmebtc Domain Glossary

Bitcoin desktop widget displaying BTC spot price and satoshi purchasing power.

## Language

**Bitcoin Price (BTC/USD)**:
The spot exchange rate of 1 Bitcoin (BTC) in United States Dollars (USD), formatted as currency with optional decimals.
_Avoid_: Bitcoin rate, BTC value, exchange rate

**Sat/USD Rate**:
The number of satoshis (1 BTC = 100,000,000 satoshis) that equivalent to 1 USD, calculated as `round(100,000,000 / btc_usd_price)` and represented as an integer.
_Avoid_: Satoshi rate, sats per dollar, purchasing power

**Satoshi (Sat)**:
The smallest atomic unit of Bitcoin, equal to 0.00000001 BTC.
_Avoid_: Fractional sat, sub-satoshi

**Widget State**:
The state of the background fetcher and cached values, tracked as `ok` (fresh fetch within 8 minutes), `stale` (no successful fetch for 8-30 minutes), or `error` (cold start failure or continuous failure > 30 minutes).
_Avoid_: Fetch status, connection status
