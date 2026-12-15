# Aegis402 — Delegated Smart-Account Policy Vault & Cryptographic `x402` SLA Escrow on Stellar Soroban

> Built for **DoraHacks — Stellar Hacks: Full Orbit** (`The '26 Mixtape`: Smart-Account Delegated Auth + `x402` AI Agent Payments + Native SAC Settlement)

---

## The Problem
Autonomous AI agents are rapidly adopting **HTTP 402 (`x402`)** machine-to-machine micropayments for paid APIs, RWA feeds, and inference endpoints. Giving an AI agent raw private keys to a treasury wallet creates catastrophic blast radius (prompt injection, infinite retry loops, rogue endpoints, or paying full price for degraded APIs that miss their SLA).

## What Aegis402 Does
**Aegis402** is a non-custodial **Soroban Smart-Account Policy Vault** written in Rust (`soroban-sdk`) that gives AI agents strictly bounded spending power on Stellar:
1. **Delegated Session Policies (`set_agent_policy`)**: Treasury owner sets per-call cap, rolling 24-hour (`17,280`-ledger) daily cap, merchant allowlist, and ledger expiration without ever sharing treasury custody.
2. **Atomic `x402` Settlement + Replay Protection (`pay_x402_invoice`)**: Agent settles `HTTP 402` invoices via Stellar Asset Contract (SAC) transfers while persistent `(agent, invoice_id)` receipts mathematically prevent double-spend / replay attacks.
3. **Deterministic SLA-Gated Escrow (`open_sla_escrow` & `settle_sla_escrow`)**: Locks agent API payments in Soroban escrow and settles pro-rata based on observed uptime (`bps`) — automatically refunding the buyer vault on SLA breaches.
4. **Instant Circuit-Breaker (`set_frozen`)**: Treasury owner can halt a compromised agent key in 1 ledger (~5s).
5. **End-to-End `x402` HTTP Gateway (`src/x402_server.mjs`)**: Real `HTTP 402 Payment Required` server that cryptographically verifies `X-Stellar-Payment-Tx` proofs directly against **Stellar Horizon Testnet** before unlocking `HTTP 200 OK`.

## Live Stellar Testnet Deployment & On-Chain Proof
- **Soroban Contract ID:** `CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C`
  - Stellar Expert: https://stellar.expert/explorer/testnet/contract/CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C
  - Stellar Lab: https://lab.stellar.org/r/testnet/contract/CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C
- **Native XLM SAC Token:** `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`
- **Public YouTube Demo Video (1m 55s, 1080p Live Stellar Testnet):** https://youtu.be/Yzbk1IgqTHY
- **Verified On-Chain Testnet Transactions:**
  1. `init_vault`: https://stellar.expert/explorer/testnet/tx/9cd241546a8ba993c84dc1b3cfa287d0754c1d4299c631d142d3032d6683b2ed
  2. `deposit` (`200 XLM` native SAC): https://stellar.expert/explorer/testnet/tx/05dd8b77d568f1fac33732e0e14b63e2bca1d4d1d2ad39caa21eeb7bde6525f9
  3. `set_agent_policy` (`25 XLM/call`, `100 XLM/day`): https://stellar.expert/explorer/testnet/tx/72d0b1f3b451f81a4a20a74b2f7f466a7a08c32acd0c0b1e2893728963bcd32c
  4. `pay_x402_invoice` (`12.50 XLM` `x402_pay` settlement): https://stellar.expert/explorer/testnet/tx/42eff8dbb95bc1d05183643dc7c313e51b372feabbeaa67ad82fd47c05b94487
  5. `open_sla_escrow` (`20 XLM`, `99.5%` min uptime): https://stellar.expert/explorer/testnet/tx/9598b619fe649f12f641e6a3226fdf7050a07eb8f0cd6c2beff87447ca4dd61b
  6. `settle_sla_escrow` (`75%` observed → `15 XLM` payout + `5 XLM` automatic buyer refund): https://stellar.expert/explorer/testnet/tx/2a460f7571c60788974ae08fbcaf0b2749f1c78091beb9ab0a4f23199ee6e2bf

## Live Stellar Testnet Screenshots

| View | Live Proof |
|---|---|
| **1. Live Testnet Control Plane & Policy Vault** | ![Dashboard](docs/screenshots/aegis_01_dashboard.png) |
| **2. Real HTTP 402 (`x402`) Payment Challenge** | ![HTTP 402](docs/screenshots/aegis_02_http402.png) |
| **3. Live Horizon Verification → HTTP 200 Unlock** | ![HTTP 200](docs/screenshots/aegis_03_http200_verified.png) |
| **4. Stellar Lab Testnet Contract Explorer (`C...`)** | ![Stellar Explorer](docs/screenshots/aegis_04_explorer.png) |

## Quickstart & Verification
See [`AGENTS.md`](AGENTS.md) for 1-command judge & AI-agent verification (`cargo test`, `npm test`, `npm start`, and live Testnet contract inspection in `deployments/testnet.json`).
