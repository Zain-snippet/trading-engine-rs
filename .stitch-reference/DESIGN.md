# Obsidian Laboratory — trading-engine-rs

Precision hardware and obsidian laboratory design system for low-latency Rust quantitative execution and order-matching terminals.

## Colors

- Surface (canvas): #0E1013 — deep volcanic slate-charcoal
- Surface Container (bento): #15181E — brushed-graphite
- Etched Border: #262B36 — 1px etched metallic
- Kinetic Copper (bids/throughput): #F59E0B
- Bioluminescent Cyan (asks/telemetry): #06B6D4
- Titanium White (primary figures): #F3F4F6
- Primary Container: #472A00
- Secondary Container: #003640
- Error Container: #690005
- Outline Variant: #44474E
- Surface Container High: #191C22
- Surface Container Highest: #2D3037
- Surface Container Low: #121419
- Error: #FF5449

## Typography

- Headers: Sora, geometric sans-serif
- Body: Spline Sans
- Numbers/Prices/Order IDs/Latency: Source Code Pro monospace with `tabular-nums`

## Layout

- Etched bento cards with 1px #262B36 borders and corner registration crosshairs (`+`)
- Top telemetry header + slim left navigation rail
- 3-column Live Execution & Matching Terminal (Order Ticket | Depth-of-Market + Chart | Order Book + Trade Tape)
