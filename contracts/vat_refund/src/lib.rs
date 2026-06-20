#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, Address, Env, String, Symbol, Vec,
};

// ---------------------------------------------------------------------------
// Storage keys
// ---------------------------------------------------------------------------
const AUTHORITY: Symbol = symbol_short!("AUTH");
const COUNTER: Symbol = symbol_short!("CNT");
const TOTAL_APPR: Symbol = symbol_short!("TAPP");

// ---------------------------------------------------------------------------
// Claim status codes (returned by `claim_status`)
// ---------------------------------------------------------------------------
pub const STATUS_NONE: u32 = 0;
pub const STATUS_PENDING: u32 = 1;
pub const STATUS_APPROVED: u32 = 2;
pub const STATUS_REJECTED: u32 = 3;

// ---------------------------------------------------------------------------
// Persistent data types
// ---------------------------------------------------------------------------

/// Per-business registration record.
#[contracttype]
#[derive(Clone)]
pub struct Business {
    pub owner: Address,
    pub tax_id: String,
    pub registered_at: u64,
    pub claims_filed: u32,
}

/// A single VAT refund claim filed by a registered business.
#[contracttype]
#[derive(Clone)]
pub struct RefundClaim {
    pub id: u64,
    pub business: Address,
    pub period: String,           // e.g. "2026-Q1"
    pub amount_requested: i128,   // in stroops / smallest fiat unit
    pub amount_approved: i128,    // 0 until approved
    pub invoice_refs: Vec<String>,
    pub status: u32,
    pub officer: Option<Address>,
    pub reason: String,           // rejection reason or "" / "APPROVED"
    pub submitted_at: u64,
    pub decided_at: u64,
}

#[contracttype]
pub enum DataKey {
    /// Per-business registration: DataKey::Biz(address)
    Biz(Address),
    /// Per-claim record: DataKey::Claim(claim_id)
    Claim(u64),
    /// Officer whitelist: DataKey::Officer(address) -> bool
    Officer(Address),
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------

#[contract]
pub struct VatRefund;

#[contractimpl]
impl VatRefund {
    /// Initialize the contract by setting the tax authority address.
    /// The authority can later whitelist tax officers and is itself a default officer.
    pub fn init(env: Env, authority: Address) {
        if env.storage().instance().has(&AUTHORITY) {
            panic!("already initialized");
        }
        authority.require_auth();

        env.storage().instance().set(&AUTHORITY, &authority);
        env.storage().instance().set(&COUNTER, &0u64);
        env.storage().instance().set(&TOTAL_APPR, &0i128);

        // Authority itself is a tax officer by default.
        env.storage()
            .persistent()
            .set(&DataKey::Officer(authority), &true);
    }

    /// Register a business so it may submit VAT refund claims.
    /// Each business is identified by its on-chain address and a national `tax_id`.
    pub fn register_business(env: Env, business: Address, tax_id: String) {
        business.require_auth();

        let key = DataKey::Biz(business.clone());
        if env.storage().persistent().has(&key) {
            panic!("business already registered");
        }
        if tax_id.len() == 0 {
            panic!("tax_id required");
        }

        let record = Business {
            owner: business.clone(),
            tax_id,
            registered_at: env.ledger().timestamp(),
            claims_filed: 0,
        };
        env.storage().persistent().set(&key, &record);
    }

    /// Submit a new VAT refund claim for `period` (e.g. "2026-Q1") with
    /// `amount` (in stroops) and a list of invoice reference strings.
    /// Returns the freshly assigned `claim_id`.
    pub fn submit_refund(
        env: Env,
        business: Address,
        period: String,
        amount: i128,
        invoice_refs: Vec<String>,
    ) -> u64 {
        business.require_auth();

        // Business must be registered.
        let biz_key = DataKey::Biz(business.clone());
        let mut biz: Business = env
            .storage()
            .persistent()
            .get(&biz_key)
            .expect("business not registered");

        // Basic validation.
        if amount <= 0 {
            panic!("amount must be positive");
        }
        if invoice_refs.is_empty() {
            panic!("at least one invoice ref required");
        }
        if period.len() == 0 {
            panic!("period required");
        }

        // Allocate the next claim id.
        let mut counter: u64 = env.storage().instance().get(&COUNTER).unwrap_or(0u64);
        counter += 1;
        env.storage().instance().set(&COUNTER, &counter);

        let claim = RefundClaim {
            id: counter,
            business: business.clone(),
            period,
            amount_requested: amount,
            amount_approved: 0,
            invoice_refs,
            status: STATUS_PENDING,
            officer: None,
            reason: String::from_str(&env, ""),
            submitted_at: env.ledger().timestamp(),
            decided_at: 0,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Claim(counter), &claim);

        // Bump the business's filing counter.
        biz.claims_filed += 1;
        env.storage().persistent().set(&biz_key, &biz);

        // Emit an event so off-chain indexers can pick it up.
        env.events().publish(
            (symbol_short!("SUBMIT"), business),
            (counter, amount),
        );

        counter
    }

    /// A whitelisted tax officer approves a pending claim with `amount_approved`
    /// (which may be ≤ the originally requested amount, e.g. after audit).
    pub fn approve_refund(env: Env, officer: Address, claim_id: u64, amount_approved: i128) {
        officer.require_auth();
        Self::ensure_officer(&env, &officer);

        let key = DataKey::Claim(claim_id);
        let mut claim: RefundClaim = env
            .storage()
            .persistent()
            .get(&key)
            .expect("claim not found");

        if claim.status != STATUS_PENDING {
            panic!("claim not pending");
        }
        if amount_approved <= 0 || amount_approved > claim.amount_requested {
            panic!("invalid approved amount");
        }

        claim.status = STATUS_APPROVED;
        claim.amount_approved = amount_approved;
        claim.officer = Some(officer.clone());
        claim.reason = String::from_str(&env, "APPROVED");
        claim.decided_at = env.ledger().timestamp();
        env.storage().persistent().set(&key, &claim);

        // Update aggregate approved volume.
        let total: i128 = env.storage().instance().get(&TOTAL_APPR).unwrap_or(0i128);
        env.storage()
            .instance()
            .set(&TOTAL_APPR, &(total + amount_approved));

        env.events().publish(
            (symbol_short!("APPROVE"), officer),
            (claim_id, amount_approved),
        );
    }

    /// A whitelisted tax officer rejects a pending claim with a human-readable `reason`.
    pub fn reject_refund(env: Env, officer: Address, claim_id: u64, reason: String) {
        officer.require_auth();
        Self::ensure_officer(&env, &officer);

        let key = DataKey::Claim(claim_id);
        let mut claim: RefundClaim = env
            .storage()
            .persistent()
            .get(&key)
            .expect("claim not found");

        if claim.status != STATUS_PENDING {
            panic!("claim not pending");
        }
        if reason.len() == 0 {
            panic!("reason required");
        }

        claim.status = STATUS_REJECTED;
        claim.officer = Some(officer.clone());
        claim.reason = reason;
        claim.decided_at = env.ledger().timestamp();
        env.storage().persistent().set(&key, &claim);

        env.events()
            .publish((symbol_short!("REJECT"), officer), claim_id);
    }

    /// Authority-only: add a new tax officer to the approval whitelist.
    pub fn add_officer(env: Env, new_officer: Address) {
        let authority: Address = env
            .storage()
            .instance()
            .get(&AUTHORITY)
            .expect("not initialized");
        authority.require_auth();

        env.storage()
            .persistent()
            .set(&DataKey::Officer(new_officer), &true);
    }

    /// Returns the status code for a claim:
    /// 0 = none / not found, 1 = pending, 2 = approved, 3 = rejected.
    pub fn claim_status(env: Env, claim_id: u64) -> u32 {
        env.storage()
            .persistent()
            .get::<DataKey, RefundClaim>(&DataKey::Claim(claim_id))
            .map(|c| c.status)
            .unwrap_or(STATUS_NONE)
    }

    /// Fetch the full claim record (for off-chain rendering).
    pub fn get_claim(env: Env, claim_id: u64) -> RefundClaim {
        env.storage()
            .persistent()
            .get(&DataKey::Claim(claim_id))
            .expect("claim not found")
    }

    /// Fetch a business's registration record.
    pub fn get_business(env: Env, business: Address) -> Business {
        env.storage()
            .persistent()
            .get(&DataKey::Biz(business))
            .expect("business not registered")
    }

    /// Whether a given address is a registered business.
    pub fn is_registered(env: Env, business: Address) -> bool {
        env.storage().persistent().has(&DataKey::Biz(business))
    }

    /// Whether a given address is an active tax officer.
    pub fn is_officer(env: Env, who: Address) -> bool {
        env.storage()
            .persistent()
            .get::<DataKey, bool>(&DataKey::Officer(who))
            .unwrap_or(false)
    }

    /// Aggregate stroops approved across all claims (useful for dashboards).
    pub fn total_refunds(env: Env) -> i128 {
        env.storage().instance().get(&TOTAL_APPR).unwrap_or(0i128)
    }

    /// Number of claims filed so far (also the latest claim id).
    pub fn claim_count(env: Env) -> u64 {
        env.storage().instance().get(&COUNTER).unwrap_or(0u64)
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    fn ensure_officer(env: &Env, who: &Address) {
        let ok: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Officer(who.clone()))
            .unwrap_or(false);
        if !ok {
            panic!("caller is not a tax officer");
        }
    }
}
