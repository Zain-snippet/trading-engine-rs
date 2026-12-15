# Marketing images

Three 1200x630 cards used for the project announcement:

| File | Console page shown |
| --- | --- |
| `dashboard.png` | `/dashboard` |
| `strategy-lab.png` | `/strategy-lab` |
| `portfolio.png` | `/portfolio` |

## Where the numbers come from

Every figure in these images was produced by this repository's own simulator,
replaying frozen candle fixtures through the same engine that trades. A
throwaway `crates/sim` example stepped the `SimEngine` over
`fixtures/ETHUSDT_4h_2023-09_2024-12.csv` and
`fixtures/BTCUSDT_4h_2020-01_2026-11-25.csv` with `candle_delay_s = 60`, so the
dashboard showed an engine that was mid-session, then stopped with one ETH/USDT
position open. Nothing in the cards is hand-written or edited: the consoles read
the snapshot the API served while the simulator held the state lock
(`lifecycle: active`, `monitoring_source: active_engine`).

These are **simulated paper sessions on historical testnet data, not live
trading and not real money**. The badge on every card says so. Any published use
of the images must keep that badge visible.

## Rebuilding

`raw/` holds the untouched console captures (taken at 1250 CSS px wide with the
dashboard in dark mode). `cards.html` and `cards.css` place them behind a scrim
with the headline, badge and repository URL.

1. Open `cards.html` in a browser at a 1200 px viewport.
2. Capture the page full-height at 1200x630 CSS px.
3. Crop each card on the 630 px boundary.

The raw captures are kept so the cards can be regenerated without re-running the
simulator; the `dashboard.png` card is also embedded at the top of the root
README.
