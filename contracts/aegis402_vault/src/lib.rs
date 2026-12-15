#![no_std]

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, BytesN, Env,
};

const LEDGERS_PER_DAY: u32 = 17_280; // ~5s per Stellar ledger -> 17,280 ledgers ~= 24h
const BPS_DENOMINATOR: i128 = 10_000;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum AegisError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    VaultFrozen = 3,
    PolicyNotFound = 4,
    PolicyExpired = 5,
    InvalidAmount = 6,
    ExceedsPerCallCap = 7,
    ExceedsDailyCap = 8,
    MerchantNotAllowed = 9,
    InvoiceAlreadySettled = 10,
    EscrowNotFound = 11,
    EscrowAlreadySettled = 12,
    InvalidBps = 13,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultConfig {
    pub owner: Address,
    pub token: Address,
    pub frozen: bool,
    pub total_settled: i128,
    pub total_refunded: i128,
    pub invoice_count: u64,
    pub escrow_count: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentPolicy {
    pub agent: Address,
    pub max_per_call: i128,
    pub daily_cap: i128,
    pub spent_in_window: i128,
    pub window_start_ledger: u32,
    pub expires_ledger: u32,
    pub allowed_merchant: Address,
    pub active: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvoiceReceipt {
    pub receipt_id: u64,
    pub agent: Address,
    pub merchant: Address,
    pub amount: i128,
    pub invoice_id: BytesN<32>,
    pub resource_hash: BytesN<32>,
    pub settled_ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlaEscrow {
    pub escrow_id: u64,
    pub agent: Address,
    pub merchant: Address,
    pub amount: i128,
    pub invoice_id: BytesN<32>,
    pub min_uptime_bps: u32,
    pub deadline_ledger: u32,
    pub settled: bool,
    pub merchant_payout: i128,
    pub buyer_refund: i128,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    Policy(Address),
    Receipt(Address, BytesN<32>),
    Escrow(u64),
}

#[contract]
pub struct Aegis402Vault;

impl Aegis402Vault {
    fn load_config(env: &Env) -> Result<VaultConfig, AegisError> {
        env.storage()
            .instance()
            .get(&DataKey::Config)
            .ok_or(AegisError::NotInitialized)
    }

    fn save_config(env: &Env, cfg: &VaultConfig) {
        env.storage().instance().set(&DataKey::Config, cfg);
    }

    fn enforce_policy_spend(
        env: &Env,
        agent: &Address,
        merchant: &Address,
        amount: i128,
    ) -> Result<AgentPolicy, AegisError> {
        if amount <= 0 {
            return Err(AegisError::InvalidAmount);
        }
        let mut policy: AgentPolicy = env
            .storage()
            .persistent()
            .get(&DataKey::Policy(agent.clone()))
            .ok_or(AegisError::PolicyNotFound)?;

        if !policy.active {
            return Err(AegisError::PolicyNotFound);
        }

        let current_ledger = env.ledger().sequence();
        if current_ledger > policy.expires_ledger {
            return Err(AegisError::PolicyExpired);
        }

        if policy.allowed_merchant != *merchant {
            return Err(AegisError::MerchantNotAllowed);
        }

        if amount > policy.max_per_call {
            return Err(AegisError::ExceedsPerCallCap);
        }

        if current_ledger.saturating_sub(policy.window_start_ledger) >= LEDGERS_PER_DAY {
            policy.window_start_ledger = current_ledger;
            policy.spent_in_window = 0;
        }

        let next_spent = policy
            .spent_in_window
            .checked_add(amount)
            .ok_or(AegisError::ExceedsDailyCap)?;
        if next_spent > policy.daily_cap {
            return Err(AegisError::ExceedsDailyCap);
        }

        policy.spent_in_window = next_spent;
        env.storage()
            .persistent()
            .set(&DataKey::Policy(agent.clone()), &policy);
        Ok(policy)
    }
}

#[contractimpl]
impl Aegis402Vault {
    /// Initializes the non-custodial smart-account policy vault backed by a Stellar Asset Contract (SAC).
    pub fn init_vault(env: Env, owner: Address, token: Address) -> Result<(), AegisError> {
        if env.storage().instance().has(&DataKey::Config) {
            return Err(AegisError::AlreadyInitialized);
        }
        owner.require_auth();
        let cfg = VaultConfig {
            owner,
            token,
            frozen: false,
            total_settled: 0,
            total_refunded: 0,
            invoice_count: 0,
            escrow_count: 0,
        };
        Self::save_config(&env, &cfg);
        Ok(())
    }

    /// Owner deposits SAC tokens (XLM / USDC) into the vault to back delegated AI agent x402 payments.
    pub fn deposit(env: Env, from: Address, amount: i128) -> Result<i128, AegisError> {
        if amount <= 0 {
            return Err(AegisError::InvalidAmount);
        }
        from.require_auth();
        let cfg = Self::load_config(&env)?;
        let token_client = token::Client::new(&env, &cfg.token);
        let vault_addr = env.current_contract_address();
        token_client.transfer(&from, &vault_addr, &amount);
        Ok(token_client.balance(&vault_addr))
    }

    /// Owner grants a bounded session-key spending policy to an autonomous AI agent.
    pub fn set_agent_policy(
        env: Env,
        agent: Address,
        max_per_call: i128,
        daily_cap: i128,
        expires_ledger: u32,
        allowed_merchant: Address,
    ) -> Result<AgentPolicy, AegisError> {
        if max_per_call <= 0 || daily_cap <= 0 || max_per_call > daily_cap {
            return Err(AegisError::InvalidAmount);
        }
        let cfg = Self::load_config(&env)?;
        cfg.owner.require_auth();

        let policy = AgentPolicy {
            agent: agent.clone(),
            max_per_call,
            daily_cap,
            spent_in_window: 0,
            window_start_ledger: env.ledger().sequence(),
            expires_ledger,
            allowed_merchant,
            active: true,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Policy(agent.clone()), &policy);
        env.events()
            .publish((symbol_short!("policy"), agent), daily_cap);
        Ok(policy)
    }

    /// Instant owner circuit-breaker freeze switch to halt compromised AI agents.
    pub fn set_frozen(env: Env, frozen: bool) -> Result<(), AegisError> {
        let mut cfg = Self::load_config(&env)?;
        cfg.owner.require_auth();
        cfg.frozen = frozen;
        Self::save_config(&env, &cfg);
        env.events().publish((symbol_short!("frozen"),), frozen);
        Ok(())
    }

    /// Autonomous AI agent settles an HTTP 402 (x402) invoice atomically within its delegated policy cap.
    /// Enforces replay protection via persistent (agent, invoice_id) receipt storage.
    pub fn pay_x402_invoice(
        env: Env,
        agent: Address,
        merchant: Address,
        amount: i128,
        invoice_id: BytesN<32>,
        resource_hash: BytesN<32>,
    ) -> Result<u64, AegisError> {
        agent.require_auth();
        let mut cfg = Self::load_config(&env)?;
        if cfg.frozen {
            return Err(AegisError::VaultFrozen);
        }

        let receipt_key = DataKey::Receipt(agent.clone(), invoice_id.clone());
        if env.storage().persistent().has(&receipt_key) {
            return Err(AegisError::InvoiceAlreadySettled);
        }

        Self::enforce_policy_spend(&env, &agent, &merchant, amount)?;

        let token_client = token::Client::new(&env, &cfg.token);
        let vault_addr = env.current_contract_address();
        token_client.transfer(&vault_addr, &merchant, &amount);

        cfg.invoice_count += 1;
        cfg.total_settled += amount;
        Self::save_config(&env, &cfg);

        let receipt = InvoiceReceipt {
            receipt_id: cfg.invoice_count,
            agent: agent.clone(),
            merchant: merchant.clone(),
            amount,
            invoice_id,
            resource_hash,
            settled_ledger: env.ledger().sequence(),
        };
        env.storage().persistent().set(&receipt_key, &receipt);
        env.events()
            .publish((symbol_short!("x402_pay"), agent, merchant), amount);
        Ok(receipt.receipt_id)
    }

    /// Agent locks an x402 API payment into SLA-Gated Escrow (funds release pro-rata based on verified uptime).
    pub fn open_sla_escrow(
        env: Env,
        agent: Address,
        merchant: Address,
        amount: i128,
        invoice_id: BytesN<32>,
        min_uptime_bps: u32,
        deadline_ledger: u32,
    ) -> Result<u64, AegisError> {
        agent.require_auth();
        if min_uptime_bps == 0 || min_uptime_bps > 10_000 {
            return Err(AegisError::InvalidBps);
        }
        let mut cfg = Self::load_config(&env)?;
        if cfg.frozen {
            return Err(AegisError::VaultFrozen);
        }
        Self::enforce_policy_spend(&env, &agent, &merchant, amount)?;

        cfg.escrow_count += 1;
        let escrow_id = cfg.escrow_count;
        Self::save_config(&env, &cfg);

        let escrow = SlaEscrow {
            escrow_id,
            agent: agent.clone(),
            merchant: merchant.clone(),
            amount,
            invoice_id,
            min_uptime_bps,
            deadline_ledger,
            settled: false,
            merchant_payout: 0,
            buyer_refund: 0,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(escrow_id), &escrow);
        env.events()
            .publish((symbol_short!("sla_open"), agent, merchant), amount);
        Ok(escrow_id)
    }

    /// Settles an SLA escrow deterministically:
    /// - observed_uptime_bps >= min_uptime_bps => 100% merchant payout, 0 refund
    /// - observed_uptime_bps < min_uptime_bps  => pro-rata payout = amount * observed / 10_000, remainder stays refunded to vault
    pub fn settle_sla_escrow(
        env: Env,
        escrow_id: u64,
        observed_uptime_bps: u32,
    ) -> Result<(i128, i128), AegisError> {
        if observed_uptime_bps > 10_000 {
            return Err(AegisError::InvalidBps);
        }
        let mut cfg = Self::load_config(&env)?;
        cfg.owner.require_auth();

        let mut escrow: SlaEscrow = env
            .storage()
            .persistent()
            .get(&DataKey::Escrow(escrow_id))
            .ok_or(AegisError::EscrowNotFound)?;
        if escrow.settled {
            return Err(AegisError::EscrowAlreadySettled);
        }

        let merchant_payout = if observed_uptime_bps >= escrow.min_uptime_bps {
            escrow.amount
        } else {
            (escrow.amount * (observed_uptime_bps as i128)) / BPS_DENOMINATOR
        };
        let buyer_refund = escrow.amount - merchant_payout;

        if merchant_payout > 0 {
            let token_client = token::Client::new(&env, &cfg.token);
            token_client.transfer(&env.current_contract_address(), &escrow.merchant, &merchant_payout);
        }

        escrow.settled = true;
        escrow.merchant_payout = merchant_payout;
        escrow.buyer_refund = buyer_refund;
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(escrow_id), &escrow);

        cfg.total_settled += merchant_payout;
        cfg.total_refunded += buyer_refund;
        Self::save_config(&env, &cfg);

        env.events().publish(
            (symbol_short!("sla_setl"), escrow_id),
            (merchant_payout, buyer_refund),
        );
        Ok((merchant_payout, buyer_refund))
    }

    pub fn get_vault_info(env: Env) -> Result<VaultConfig, AegisError> {
        Self::load_config(&env)
    }

    pub fn get_policy(env: Env, agent: Address) -> Result<AgentPolicy, AegisError> {
        env.storage()
            .persistent()
            .get(&DataKey::Policy(agent))
            .ok_or(AegisError::PolicyNotFound)
    }

    pub fn get_receipt(
        env: Env,
        agent: Address,
        invoice_id: BytesN<32>,
    ) -> Option<InvoiceReceipt> {
        env.storage()
            .persistent()
            .get(&DataKey::Receipt(agent, invoice_id))
    }

    pub fn get_escrow(env: Env, escrow_id: u64) -> Option<SlaEscrow> {
        env.storage().persistent().get(&DataKey::Escrow(escrow_id))
    }
}

#[cfg(test)]
mod test;
