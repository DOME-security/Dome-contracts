//! Example integration: a bounty escrow that checks the Dome Registry before
//! paying out.
//!
//! A funder locks tokens for a payee. To release them, the funder names the
//! deliverable by its SHA-256 (a release tarball, a build artifact, a patch).
//! If the Dome Registry lists that hash as known bad, the release fails and
//! the tokens stay in escrow; the funder can still refund.
//!
//! The registry is reached through the [`DomeRegistry`] trait below, which is
//! all another contract needs: copy it, pass the registry's contract id, call
//! `is_known_bad`. There is no dependency on the registry crate.
//!
//! This is an example, not audited code. Don't hold real value with it.
#![no_std]

#[cfg(test)]
extern crate std;
#[cfg(test)]
mod test;

use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype, token,
    Address, BytesN, Env,
};

/// The part of the Dome Registry interface this contract uses. Copy it into
/// your own contract; `#[contractclient]` generates `DomeRegistryClient`.
///
/// `is_known_bad` is true only for indicators that reached M-of-N curator
/// approval and were not retracted.
#[contractclient(name = "DomeRegistryClient")]
pub trait DomeRegistry {
    fn is_known_bad(env: Env, hash: BytesN<32>) -> bool;
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// Amount must be positive.
    InvalidAmount = 1,
    /// No bounty with this id.
    BountyNotFound = 2,
    /// The bounty was already released or refunded.
    BountyClosed = 3,
    /// The Dome Registry lists the deliverable's hash as known bad.
    KnownBadArtifact = 4,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Open,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bounty {
    pub funder: Address,
    pub payee: Address,
    pub amount: i128,
    pub status: Status,
    /// SHA-256 of the deliverable the bounty was released for.
    pub artifact: Option<BytesN<32>>,
}

#[contracttype]
enum DataKey {
    Registry,
    Token,
    NextId,
    Bounty(u32),
}

#[contractevent(topics = ["bounty_created"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyCreated {
    #[topic]
    pub id: u32,
    pub funder: Address,
    pub payee: Address,
    pub amount: i128,
}

#[contractevent(topics = ["bounty_released"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyReleased {
    #[topic]
    pub id: u32,
    pub artifact: BytesN<32>,
}

#[contractevent(topics = ["bounty_refunded"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BountyRefunded {
    #[topic]
    pub id: u32,
}

/// About 30 days of 5-second ledgers.
const TTL: u32 = 30 * 17_280;
const TTL_THRESHOLD: u32 = TTL - 17_280;

#[contract]
pub struct BountyEscrow;

#[contractimpl]
impl BountyEscrow {
    /// `registry` is the Dome Registry contract id (see docs/deployments.md),
    /// `token` the Stellar Asset Contract or SEP-41 token bounties are paid in.
    pub fn __constructor(env: Env, registry: Address, token: Address) {
        env.storage().instance().set(&DataKey::Registry, &registry);
        env.storage().instance().set(&DataKey::Token, &token);
    }

    pub fn registry(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Registry).unwrap()
    }

    /// Locks `amount` of the funder's tokens for `payee`. Returns the id.
    pub fn create(env: Env, funder: Address, payee: Address, amount: i128) -> Result<u32, Error> {
        funder.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        token(&env).transfer(&funder, env.current_contract_address(), &amount);

        let id: u32 = env.storage().instance().get(&DataKey::NextId).unwrap_or(0);
        env.storage().instance().set(&DataKey::NextId, &(id + 1));
        let bounty = Bounty {
            funder: funder.clone(),
            payee: payee.clone(),
            amount,
            status: Status::Open,
            artifact: None,
        };
        save(&env, id, &bounty);
        BountyCreated {
            id,
            funder,
            payee,
            amount,
        }
        .publish(&env);
        Ok(id)
    }

    /// Pays the payee for the deliverable whose SHA-256 is `artifact`, unless
    /// the Dome Registry lists that hash as known bad. Funder only.
    ///
    /// The check fails closed: if the registry call traps, so does this one,
    /// and nothing is paid.
    pub fn release(env: Env, id: u32, artifact: BytesN<32>) -> Result<(), Error> {
        let mut bounty = open_bounty(&env, id)?;
        bounty.funder.require_auth();

        let registry = DomeRegistryClient::new(&env, &Self::registry(env.clone()));
        if registry.is_known_bad(&artifact) {
            return Err(Error::KnownBadArtifact);
        }

        token(&env).transfer(
            &env.current_contract_address(),
            &bounty.payee,
            &bounty.amount,
        );
        bounty.status = Status::Released;
        bounty.artifact = Some(artifact.clone());
        save(&env, id, &bounty);
        BountyReleased { id, artifact }.publish(&env);
        Ok(())
    }

    /// Returns the tokens of an open bounty to its funder. Funder only.
    pub fn refund(env: Env, id: u32) -> Result<(), Error> {
        let mut bounty = open_bounty(&env, id)?;
        bounty.funder.require_auth();

        token(&env).transfer(
            &env.current_contract_address(),
            &bounty.funder,
            &bounty.amount,
        );
        bounty.status = Status::Refunded;
        save(&env, id, &bounty);
        BountyRefunded { id }.publish(&env);
        Ok(())
    }

    pub fn bounty(env: Env, id: u32) -> Option<Bounty> {
        env.storage().persistent().get(&DataKey::Bounty(id))
    }
}

fn token(env: &Env) -> token::Client<'_> {
    let id: Address = env.storage().instance().get(&DataKey::Token).unwrap();
    token::Client::new(env, &id)
}

fn open_bounty(env: &Env, id: u32) -> Result<Bounty, Error> {
    let bounty: Bounty = env
        .storage()
        .persistent()
        .get(&DataKey::Bounty(id))
        .ok_or(Error::BountyNotFound)?;
    if bounty.status != Status::Open {
        return Err(Error::BountyClosed);
    }
    Ok(bounty)
}

fn save(env: &Env, id: u32, bounty: &Bounty) {
    let key = DataKey::Bounty(id);
    env.storage().persistent().set(&key, bounty);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL);
    env.storage().instance().extend_ttl(TTL_THRESHOLD, TTL);
}
