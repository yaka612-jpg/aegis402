# Aegis402 — AI Agent Spending Vault & x402 SLA Escrow on Stellar Soroban

- **Track:** DoraHacks — Stellar Hacks: Full Orbit (`The '26 Mixtape`)
- **Public Demo Video:** https://youtu.be/waFX8V9imCI
- **Live Stellar Testnet Contract:** `CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C`
  - Stellar Expert: https://stellar.expert/explorer/testnet/contract/CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C
  - Stellar Lab: https://lab.stellar.org/r/testnet/contract/CAWPNNW2HG6IVIDA5YIWUZUGCWERN7KY4JHRGVRQUN7GVQRJ3FRMOE7C

---

## Problem
- AI agents paying `HTTP 402 (x402)` API invoices cannot safely hold raw treasury private keys.
- Agents need strict on-chain spend limits and automatic refunds when paid APIs fail their SLA.

## What It Does
- **Delegated Spend Caps (`set_agent_policy`):** Sets per-call caps, 24-hour rolling limits, merchant allowlists, and expiry without sharing treasury custody.
- **Replay-Safe `x402` Settlement (`pay_x402_invoice`):** Pays `HTTP 402` invoices via Native XLM Stellar Asset Contract (SAC) and blocks duplicate invoice IDs.
- **Automatic SLA Refunds (`open_sla_escrow` / `settle_sla_escrow`):** Locks payments in Soroban escrow and auto-refunds buyers pro-rata when observed uptime misses SLA.
- **1-Ledger Kill Switch + Live Horizon Gateway:** `set_frozen` halts compromised agent keys in 1 ledger (~5s), backed by a real `HTTP 402 -> 200` Stellar Horizon verifier (`src/x402_server.mjs`).

## Live Stellar Testnet Proof
- **Native XLM SAC Token:** `CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC`
- **6 Verified On-Chain Testnet Transactions:**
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
See [`AGENTS.md`](AGENTS.md) for 1-command verification (`cargo test` 7/7, `npm test` 3/3, `npm start`, and `deployments/testnet.json`).
