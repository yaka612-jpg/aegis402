#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, BytesN, Env,
};

fn setup_env() -> (
    Env,
    Aegis402VaultClient<'static>,
    TokenClient<'static>,
    Address,
    Address,
    Address,
) {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| {
        li.sequence_number = 1_000;
    });

    let owner = Address::generate(&env);
    let agent = Address::generate(&env);
    let merchant = Address::generate(&env);

    let sac = env.register_stellar_asset_contract_v2(owner.clone());
    let token_admin = StellarAssetClient::new(&env, &sac.address());
    let token = TokenClient::new(&env, &sac.address());
    token_admin.mint(&owner, &500_000_000);

    let contract_id = env.register(Aegis402Vault, ());
    let client = Aegis402VaultClient::new(&env, &contract_id);

    client.init_vault(&owner, &sac.address());
    client.deposit(&owner, &200_000_000);
    client.set_agent_policy(&agent, &50_000_000, &100_000_000, &50_000, &merchant);

    (env, client, token, owner, agent, merchant)
}

#[test]
fn test_x402_invoice_happy_path_and_receipt() {
    let (env, client, token, _owner, agent, merchant) = setup_env();
    let inv = BytesN::from_array(&env, &[7u8; 32]);
    let res_hash = BytesN::from_array(&env, &[9u8; 32]);

    let rid = client.pay_x402_invoice(&agent, &merchant, &25_000_000, &inv, &res_hash);
    assert_eq!(rid, 1);
    assert_eq!(token.balance(&merchant), 25_000_000);

    let receipt = client.get_receipt(&agent, &inv).unwrap();
    assert_eq!(receipt.amount, 25_000_000);
    assert_eq!(receipt.receipt_id, 1);

    let info = client.get_vault_info();
    assert_eq!(info.total_settled, 25_000_000);
    assert_eq!(info.invoice_count, 1);
}

#[test]
fn test_x402_replay_attack_rejected() {
    let (env, client, _token, _owner, agent, merchant) = setup_env();
    let inv = BytesN::from_array(&env, &[11u8; 32]);
    let res_hash = BytesN::from_array(&env, &[12u8; 32]);

    client.pay_x402_invoice(&agent, &merchant, &10_000_000, &inv, &res_hash);
    let dup = client.try_pay_x402_invoice(&agent, &merchant, &10_000_000, &inv, &res_hash);
    assert_eq!(dup, Err(Ok(AegisError::InvoiceAlreadySettled)));
}

#[test]
fn test_per_call_and_daily_caps_enforced() {
    let (env, client, _token, _owner, agent, merchant) = setup_env();
    let res_hash = BytesN::from_array(&env, &[1u8; 32]);

    // Exceeds per-call cap (50M)
    let over_call = client.try_pay_x402_invoice(
        &agent,
        &merchant,
        &60_000_000,
        &BytesN::from_array(&env, &[1u8; 32]),
        &res_hash,
    );
    assert_eq!(over_call, Err(Ok(AegisError::ExceedsPerCallCap)));

    // Two valid calls of 50M hit 100M daily cap
    client.pay_x402_invoice(&agent, &merchant, &50_000_000, &BytesN::from_array(&env, &[2u8; 32]), &res_hash);
    client.pay_x402_invoice(&agent, &merchant, &50_000_000, &BytesN::from_array(&env, &[3u8; 32]), &res_hash);

    // Third call exceeds daily cap
    let over_day = client.try_pay_x402_invoice(
        &agent,
        &merchant,
        &1_000_000,
        &BytesN::from_array(&env, &[4u8; 32]),
        &res_hash,
    );
    assert_eq!(over_day, Err(Ok(AegisError::ExceedsDailyCap)));
}

#[test]
fn test_unauthorized_merchant_rejected() {
    let (env, client, _token, _owner, agent, _merchant) = setup_env();
    let rogue = Address::generate(&env);
    let res = client.try_pay_x402_invoice(
        &agent,
        &rogue,
        &10_000_000,
        &BytesN::from_array(&env, &[5u8; 32]),
        &BytesN::from_array(&env, &[6u8; 32]),
    );
    assert_eq!(res, Err(Ok(AegisError::MerchantNotAllowed)));
}

#[test]
fn test_sla_escrow_pro_rata_rebate_on_breach() {
    let (env, client, token, _owner, agent, merchant) = setup_env();
    let inv = BytesN::from_array(&env, &[21u8; 32]);

    // Require 99.50% uptime (9950 bps); observed uptime drops to 75.00% (7500 bps) -> 25% buyer refund!
    let eid = client.open_sla_escrow(&agent, &merchant, &40_000_000, &inv, &9_950, &5_000);
    let (payout, refund) = client.settle_sla_escrow(&eid, &7_500);
    assert_eq!(payout, 30_000_000);
    assert_eq!(refund, 10_000_000);
    assert_eq!(token.balance(&merchant), 30_000_000);

    let info = client.get_vault_info();
    assert_eq!(info.total_refunded, 10_000_000);
}

#[test]
fn test_emergency_freeze_halts_agent_immediately() {
    let (env, client, _token, _owner, agent, merchant) = setup_env();
    client.set_frozen(&true);
    let blocked = client.try_pay_x402_invoice(
        &agent,
        &merchant,
        &5_000_000,
        &BytesN::from_array(&env, &[31u8; 32]),
        &BytesN::from_array(&env, &[32u8; 32]),
    );
    assert_eq!(blocked, Err(Ok(AegisError::VaultFrozen)));
}

#[test]
fn test_policy_expiry_blocks_stale_session_key() {
    let (env, client, _token, _owner, agent, merchant) = setup_env();
    env.ledger().with_mut(|li| {
        li.sequence_number = 60_000; // past expires_ledger=50_000
    });
    let expired = client.try_pay_x402_invoice(
        &agent,
        &merchant,
        &5_000_000,
        &BytesN::from_array(&env, &[41u8; 32]),
        &BytesN::from_array(&env, &[42u8; 32]),
    );
    assert_eq!(expired, Err(Ok(AegisError::PolicyExpired)));
}
