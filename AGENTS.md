# AGENTS.md — Machine-Readable Run & Verification Guide for Aegis402

## Purpose
`Aegis402` is a non-custodial Stellar Soroban Smart-Account Policy Vault and `HTTP 402 (x402)` AI-Agent Micropayment + SLA Escrow protocol deployed live on **Stellar Testnet**.

## Quick Verification Commands (For Judges & AI Agents)
1. **Run Rust Soroban Smart Contract Unit Tests (`7/7` invariants):**
   ```bash
   cargo test
   ```
2. **Build Optimized Soroban Wasm:**
   ```bash
   stellar contract build
   ```
3. **Run Node.js `HTTP 402 (x402)` Integration & Secret Hygiene Tests (zero npm install needed, Node 20+):**
   ```bash
   npm test
   ```
4. **Inspect Live Deployed Stellar Testnet Contract & Verified Transaction Hashes:**
   Read `deployments/testnet.json` — contains the live Testnet `contractId` (`C...`), native XLM SAC token address, public keys, and clickable `stellar.expert` transaction URLs.
5. **Start Live `x402` Gateway & Interactive Testnet Control Plane:**
   ```bash
   npm start
   # Open http://127.0.0.1:8788
   ```
6. **Test `HTTP 402 -> Stellar Testnet Verification -> HTTP 200` via curl:**
   ```bash
   # Step 1: Expect HTTP 402 Payment Required
   curl -i http://127.0.0.1:8788/api/x402/institutional-rwa-feed

   # Step 2: Retry with a real verified agent tx hash from deployments/testnet.json -> Expect HTTP 200 OK
   TX=$(node -e "const d=require('./deployments/testnet.json'); console.log(d.verifiedTransactions.agentTransactions[0].hash)")
   curl -i -H "X-Stellar-Payment-Tx: $TX" http://127.0.0.1:8788/api/x402/institutional-rwa-feed
   ```

## Security Rules
- Ephemeral Testnet keys are stored exclusively inside `.secrets/` (gitignored).
- Never commit Stellar secret keys (`S...`) or `.env` files.
