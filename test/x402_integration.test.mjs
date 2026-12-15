import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { createAegisServer, loadDeployment, verifyStellarTestnetTx } from '../src/x402_server.mjs';

test('verifyStellarTestnetTx rejects malformed hashes cleanly', async () => {
  const bad = await verifyStellarTestnetTx('not-a-hash', 'https://horizon-testnet.stellar.org', {
    agentPublicKey: 'GBT462C5ECFWZLXW3O7K4ZDT5TUY7DXD5G6NRA2FFQFPQGPMDXVQU5JD',
    requireSorobanInvoke: true,
  });
  assert.equal(bad.verified, false);
});

test('HTTP 402 x402 endpoint challenges unpaid agents and unlocks on verified Stellar Testnet tx', async () => {
  const server = createAegisServer({
    verifyTxFn: async (hash, _horizon, expected) => ({
      verified: hash === 'a'.repeat(64) && Boolean(expected?.agentPublicKey) && Boolean(expected?.requireSorobanInvoke),
      hash,
      ledger: 999999,
      invokedSoroban: true,
      explorerUrl: `https://stellar.expert/explorer/testnet/tx/${hash}`,
    }),
    fetchLedgerFn: async () => ({ sequence: 999999 }),
  });

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address();
  const base = `http://127.0.0.1:${port}`;

  try {
    // 1. Unpaid request -> HTTP 402
    const r402 = await fetch(`${base}/api/x402/institutional-rwa-feed`);
    assert.equal(r402.status, 402);
    const body402 = await r402.json();
    assert.equal(body402.error, 'PAYMENT_REQUIRED');
    assert.equal(body402.protocol, 'x402-stellar-soroban-v1');

    // 2. Invalid payment proof -> HTTP 402
    const rBad = await fetch(`${base}/api/x402/institutional-rwa-feed`, {
      headers: { 'X-Stellar-Payment-Tx': 'deadbeef' },
    });
    assert.equal(rBad.status, 402);

    // 3. Verified Stellar Testnet payment proof -> HTTP 200
    const r200 = await fetch(`${base}/api/x402/institutional-rwa-feed`, {
      headers: { 'X-Stellar-Payment-Tx': 'a'.repeat(64) },
    });
    assert.equal(r200.status, 200);
    const body200 = await r200.json();
    assert.equal(body200.status, 'UNLOCKED_VIA_STELLAR_X402');
    assert.equal(body200.verifiedOnChainProof.verified, true);
  } finally {
    server.close();
  }
});

test('deployments/testnet.json contains live Contract ID and zero secret keys', () => {
  const dep = loadDeployment();
  assert.match(dep.contractId, /^C[A-Z2-7]{55}$/);
  assert.match(dep.ownerPublicKey, /^G[A-Z2-7]{55}$/);
  assert.match(dep.agentPublicKey, /^G[A-Z2-7]{55}$/);
  assert.match(dep.merchantPublicKey, /^G[A-Z2-7]{55}$/);
  const raw = fs.readFileSync(path.resolve(import.meta.dirname, '../deployments/testnet.json'), 'utf8');
  assert.equal(/\bS[A-Z2-7]{55}\b/.test(raw), false, 'Must never expose Stellar secret keys');
});
