#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:/Users/charles/.gemini/antigravity/scratch/aegis402/.tools/bin:/Users/charles/.gemini/antigravity/scratch/clauseledger/.tools/node-v24.24.0-darwin-arm64/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

mkdir -p .secrets deployments

echo "=== 1. Running Rust Soroban Unit Tests (cargo test) ==="
cargo test --locked 2>&1 || cargo test

echo "=== 2. Building Optimized Soroban Wasm Contract ==="
stellar contract build
WASM_PATH="$(find target -path '*/release/aegis402_vault.wasm' | head -n 1)"
if [ -z "$WASM_PATH" ]; then
  echo "ERROR: compiled aegis402_vault.wasm not found" >&2
  exit 1
fi
echo "Built Wasm: $WASM_PATH ($(ls -lh "$WASM_PATH" | awk '{print $5}'))"

echo "=== 3. Generating & Funding Ephemeral Stellar Testnet Identities (stored in gitignored .secrets/) ==="
export STELLAR_CONFIG_DIR="$ROOT_DIR/.secrets/stellar-config"
mkdir -p "$STELLAR_CONFIG_DIR"

for role in aegis_owner aegis_agent aegis_merchant; do
  if ! stellar keys address "$role" >/dev/null 2>&1; then
    stellar keys generate "$role" --network testnet --fund
  fi
done

OWNER_PUB="$(stellar keys address aegis_owner)"
AGENT_PUB="$(stellar keys address aegis_agent)"
MERCHANT_PUB="$(stellar keys address aegis_merchant)"
echo "Owner:    $OWNER_PUB"
echo "Agent:    $AGENT_PUB"
echo "Merchant: $MERCHANT_PUB"

echo "=== 4. Resolving Native XLM Stellar Asset Contract (SAC) on Testnet ==="
SAC_TOKEN="$(stellar contract id asset --asset native --network testnet)"
echo "Native XLM SAC: $SAC_TOKEN"

echo "=== 5. Deploying Aegis402Vault to Stellar Testnet ==="
CONTRACT_ID="$(stellar contract deploy --wasm "$WASM_PATH" --source aegis_owner --network testnet | tail -n 1 | tr -d '[:space:]')"
echo "Deployed Contract ID: $CONTRACT_ID"

echo "=== 6. Executing Real On-Chain Testnet Transactions ==="
# Fetch current testnet ledger sequence
LATEST_LEDGER="$(curl -s -X POST https://soroban-testnet.stellar.org -H 'Content-Type: application/json' -d '{"jsonrpc":"2.0","id":1,"method":"getLatestLedger"}' | node -e 'const d=JSON.parse(require("fs").readFileSync(0,"utf8")); console.log(d.result.sequence);')"
EXPIRES_LEDGER=$((LATEST_LEDGER + 120000))
echo "Latest Testnet Ledger: $LATEST_LEDGER | Policy Expires: $EXPIRES_LEDGER"

stellar contract invoke --id "$CONTRACT_ID" --source aegis_owner --network testnet -- \
  init_vault --owner "$OWNER_PUB" --token "$SAC_TOKEN"

stellar contract invoke --id "$CONTRACT_ID" --source aegis_owner --network testnet -- \
  deposit --from "$OWNER_PUB" --amount 2000000000

stellar contract invoke --id "$CONTRACT_ID" --source aegis_owner --network testnet -- \
  set_agent_policy \
  --agent "$AGENT_PUB" \
  --max_per_call 250000000 \
  --daily_cap 1000000000 \
  --expires_ledger "$EXPIRES_LEDGER" \
  --allowed_merchant "$MERCHANT_PUB"

INVOICE_HEX="a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90"
RESOURCE_HEX="11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff"
ESCROW_INV_HEX="ff00ee11dd22cc33bb44aa5599668877ff00ee11dd22cc33bb44aa5599668877"

stellar contract invoke --id "$CONTRACT_ID" --source aegis_agent --network testnet -- \
  pay_x402_invoice \
  --agent "$AGENT_PUB" \
  --merchant "$MERCHANT_PUB" \
  --amount 125000000 \
  --invoice_id "$INVOICE_HEX" \
  --resource_hash "$RESOURCE_HEX"

stellar contract invoke --id "$CONTRACT_ID" --source aegis_agent --network testnet -- \
  open_sla_escrow \
  --agent "$AGENT_PUB" \
  --merchant "$MERCHANT_PUB" \
  --amount 200000000 \
  --invoice_id "$ESCROW_INV_HEX" \
  --min_uptime_bps 9950 \
  --deadline_ledger "$EXPIRES_LEDGER"

stellar contract invoke --id "$CONTRACT_ID" --source aegis_owner --network testnet -- \
  settle_sla_escrow \
  --escrow_id 1 \
  --observed_uptime_bps 7500

echo "=== 7. Reading Verified On-Chain State & Horizon Transaction Hashes ==="
VAULT_INFO="$(stellar contract invoke --id "$CONTRACT_ID" --source aegis_owner --network testnet -- get_vault_info)"
echo "On-Chain Vault Info: $VAULT_INFO"

node - "$OWNER_PUB" "$AGENT_PUB" "$MERCHANT_PUB" "$CONTRACT_ID" "$SAC_TOKEN" "$LATEST_LEDGER" "$EXPIRES_LEDGER" "$INVOICE_HEX" "$RESOURCE_HEX" "$ESCROW_INV_HEX" <<'NODE_EOF'
const fs = require('node:fs');
const [ownerPub, agentPub, merchantPub, contractId, sacToken, latestLedger, expiresLedger, invoiceHex, resourceHex, escrowInvHex] = process.argv.slice(2);

async function fetchTxs(account) {
  const res = await fetch(`https://horizon-testnet.stellar.org/accounts/${account}/transactions?order=desc&limit=10`);
  if (!res.ok) return [];
  const data = await res.json();
  return (data._embedded?.records || []).map((r) => ({
    hash: r.hash,
    ledger: r.ledger,
    createdAt: r.created_at,
    successful: r.successful,
    explorerUrl: `https://stellar.expert/explorer/testnet/tx/${r.hash}`,
  }));
}

(async () => {
  const ownerTxs = await fetchTxs(ownerPub);
  const agentTxs = await fetchTxs(agentPub);
  const deployment = {
    project: 'Aegis402',
    network: 'Stellar Testnet',
    networkPassphrase: 'Test SDF Network ; September 2015',
    rpcUrl: 'https://soroban-testnet.stellar.org',
    horizonUrl: 'https://horizon-testnet.stellar.org',
    deployedAtUtc: new Date().toISOString(),
    contractId,
    contractExplorerUrl: `https://stellar.expert/explorer/testnet/contract/${contractId}`,
    sacTokenId: sacToken,
    ownerPublicKey: ownerPub,
    agentPublicKey: agentPub,
    merchantPublicKey: merchantPub,
    deployedLedger: Number(latestLedger),
    policyExpiresLedger: Number(expiresLedger),
    demoInvoiceIdHex: invoiceHex,
    demoResourceHashHex: resourceHex,
    demoEscrowInvoiceIdHex: escrowInvHex,
    verifiedTransactions: {
      ownerTransactions: ownerTxs,
      agentTransactions: agentTxs,
    },
  };
  fs.writeFileSync('deployments/testnet.json', JSON.stringify(deployment, null, 2));
  console.log('Saved deployments/testnet.json with', ownerTxs.length, 'owner txs and', agentTxs.length, 'agent txs.');
})();
NODE_EOF
