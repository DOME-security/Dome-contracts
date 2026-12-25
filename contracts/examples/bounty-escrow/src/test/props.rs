//! Property-based tests for token conservation and bounty immutability.
//!
//! Random sequences of `create`, `release`, `refund` and registry indicator
//! updates run against the real `BountyEscrow`, `DomeRegistry` and Stellar
//! Asset Contract, checked step-by-step against a plain Rust model:
//!
//! - `sum(funders) + sum(payees) + escrow` stays constant across every step;
//! - `escrow` balance always equals the sum of all `Open` bounty amounts;
//! - known-bad releases fail with `KnownBadArtifact` without moving tokens;
//! - double releases, refunds after release and double refunds fail with
//!   `BountyClosed`, and unknown ids fail with `BountyNotFound`;
//! - once a bounty reaches `Released` or `Refunded`, its stored record never
//!   changes on any subsequent step.

use std::collections::BTreeMap;
use std::vec::Vec;

use proptest::prelude::*;
use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env,
};

use dome_registry::{DomeRegistry as Registry, DomeRegistryClient as RegistryClient};

use super::{hash, indicator};
use crate::{Bounty, BountyEscrow, BountyEscrowClient, Error, Status};

const FUNDERS: usize = 2;
const PAYEES: usize = 2;
const ARTIFACTS: u8 = 4;
const ID_SLOTS: u32 = 8;
const INITIAL_FUNDER_BALANCE: i128 = 100_000;
const TOTAL_SUPPLY: i128 = INITIAL_FUNDER_BALANCE * (FUNDERS as i128);

#[derive(Clone, Debug)]
enum Op {
    Create { funder: u8, payee: u8, amount: i128 },
    Release { id: u32, artifact: u8 },
    Refund { id: u32 },
    FlagBad { artifact: u8 },
    RetractBad { artifact: u8 },
}

fn op() -> impl Strategy<Value = Op> {
    let funder = 0..(FUNDERS as u8);
    let payee = 0..(PAYEES as u8);
    let artifact = 0..ARTIFACTS;
    let id = 0..ID_SLOTS;
    let amount = prop_oneof![
        1 => -250i128..=0,
        5 => 1i128..=2_500,
    ];
    prop_oneof![
        4 => (funder, payee, amount).prop_map(|(funder, payee, amount)| Op::Create {
            funder,
            payee,
            amount,
        }),
        5 => (id.clone(), artifact.clone()).prop_map(|(id, artifact)| Op::Release { id, artifact }),
        3 => id.prop_map(|id| Op::Refund { id }),
        2 => artifact.clone().prop_map(|artifact| Op::FlagBad { artifact }),
        1 => artifact.prop_map(|artifact| Op::RetractBad { artifact }),
    ]
}
#[derive(Clone, Debug)]
struct ModelBounty {
    funder: u8,
    payee: u8,
    amount: i128,
    status: Status,
    artifact: Option<u8>,
}

struct Model {
    funder_balances: [i128; FUNDERS],
    payee_balances: [i128; PAYEES],
    escrow_balance: i128,
    known_bad: [bool; ARTIFACTS as usize],
    bounties: Vec<ModelBounty>,
}

impl Model {
    fn new() -> Self {
        let mut known_bad = [false; ARTIFACTS as usize];
        known_bad[1] = true;
        Self {
            funder_balances: [INITIAL_FUNDER_BALANCE; FUNDERS],
            payee_balances: [0; PAYEES],
            escrow_balance: 0,
            known_bad,
            bounties: Vec::new(),
        }
    }

    fn create(&mut self, funder: u8, payee: u8, amount: i128) -> Result<u32, Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let id = self.bounties.len() as u32;
        self.funder_balances[funder as usize] -= amount;
        self.escrow_balance += amount;
        self.bounties.push(ModelBounty {
            funder,
            payee,
            amount,
            status: Status::Open,
            artifact: None,
        });
        Ok(id)
    }

    fn release(&mut self, id: u32, artifact: u8) -> Result<(), Error> {
        let entry = self
            .bounties
            .get_mut(id as usize)
            .ok_or(Error::BountyNotFound)?;
        if entry.status != Status::Open {
            return Err(Error::BountyClosed);
        }
        if self.known_bad[artifact as usize] {
            return Err(Error::KnownBadArtifact);
        }
        self.escrow_balance -= entry.amount;
        self.payee_balances[entry.payee as usize] += entry.amount;
        entry.status = Status::Released;
        entry.artifact = Some(artifact);
        Ok(())
    }

    fn refund(&mut self, id: u32) -> Result<(), Error> {
        let entry = self
            .bounties
            .get_mut(id as usize)
            .ok_or(Error::BountyNotFound)?;
        if entry.status != Status::Open {
            return Err(Error::BountyClosed);
        }
        self.escrow_balance -= entry.amount;
        self.funder_balances[entry.funder as usize] += entry.amount;
        entry.status = Status::Refunded;
        Ok(())
    }
}
fn outcome<T, C, I: core::fmt::Debug>(
    r: Result<Result<T, C>, Result<Error, I>>,
) -> Result<T, Error> {
    match r {
        Ok(Ok(val)) => Ok(val),
        Ok(Err(_)) => panic!("unexpected value conversion failure"),
        Err(Ok(e)) => Err(e),
        Err(Err(e)) => panic!("host error instead of a contract error: {e:?}"),
    }
}

fn run(ops: Vec<Op>) -> Result<(), TestCaseError> {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let registry_id = env.register(Registry, (&admin, 2u32));
    let registry = RegistryClient::new(&env, &registry_id);
    let curators = [Address::generate(&env), Address::generate(&env)];
    for c in &curators {
        registry.add_curator(c);
    }

    let issuer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(issuer);
    let token = TokenClient::new(&env, &sac.address());
    let mint_client = StellarAssetClient::new(&env, &sac.address());

    let funders: Vec<Address> = (0..FUNDERS).map(|_| Address::generate(&env)).collect();
    for funder in &funders {
        mint_client.mint(funder, &INITIAL_FUNDER_BALANCE);
    }
    let payees: Vec<Address> = (0..PAYEES).map(|_| Address::generate(&env)).collect();

    let escrow_id = env.register(BountyEscrow, (&registry_id, &sac.address()));
    let escrow = BountyEscrowClient::new(&env, &escrow_id);

    // Pre-activate artifact slot 1 as known-bad in the registry.
    let initial_bad = indicator(&env, 10 + 1);
    registry.propose(&curators[0], &initial_bad);
    registry.approve(&curators[1], &initial_bad.hash);

    let artifact_hash = |slot: u8| -> BytesN<32> { hash(&env, 10 + slot) };

    let mut model = Model::new();
    let mut closed_snapshots: BTreeMap<u32, Bounty> = BTreeMap::new();
    for step in &ops {
        match *step {
            Op::Create {
                funder,
                payee,
                amount,
            } => {
                let expected = model.create(funder, payee, amount);
                let got = outcome(escrow.try_create(
                    &funders[funder as usize],
                    &payees[payee as usize],
                    &amount,
                ));
                prop_assert_eq!(got, expected, "op {:?}", step);
            }
            Op::Release { id, artifact } => {
                let expected = model.release(id, artifact);
                let h = artifact_hash(artifact);
                let got = outcome(escrow.try_release(&id, &h));
                prop_assert_eq!(got, expected, "op {:?}", step);
            }
            Op::Refund { id } => {
                let expected = model.refund(id);
                let got = outcome(escrow.try_refund(&id));
                prop_assert_eq!(got, expected, "op {:?}", step);
            }
            Op::FlagBad { artifact } => {
                if !model.known_bad[artifact as usize] {
                    let ind = indicator(&env, 10 + artifact);
                    registry.propose(&curators[0], &ind);
                    registry.approve(&curators[1], &ind.hash);
                    model.known_bad[artifact as usize] = true;
                }
            }
            Op::RetractBad { artifact } => {
                if model.known_bad[artifact as usize] {
                    let h = artifact_hash(artifact);
                    registry.retract(&curators[0], &h, &hash(&env, 0xdd));
                    model.known_bad[artifact as usize] = false;
                }
            }
        }
        // 1. Token conservation: sum(funders) + sum(payees) + escrow == TOTAL_SUPPLY.
        let mut total_funders = 0i128;
        for (idx, funder) in funders.iter().enumerate() {
            let bal = token.balance(funder);
            prop_assert_eq!(bal, model.funder_balances[idx], "funder {} balance", idx);
            total_funders += bal;
        }
        let mut total_payees = 0i128;
        for (idx, payee) in payees.iter().enumerate() {
            let bal = token.balance(payee);
            prop_assert_eq!(bal, model.payee_balances[idx], "payee {} balance", idx);
            total_payees += bal;
        }
        let escrow_bal = token.balance(&escrow.address);
        prop_assert_eq!(escrow_bal, model.escrow_balance, "escrow balance");
        prop_assert_eq!(
            total_funders + total_payees + escrow_bal,
            TOTAL_SUPPLY,
            "token conservation violated after {:?}",
            step
        );

        // 2. Escrow balance equals sum of Open bounties, and closed bounties never change.
        let mut open_sum = 0i128;
        for (idx, expected_bounty) in model.bounties.iter().enumerate() {
            let id = idx as u32;
            let stored = escrow.bounty(&id);
            prop_assert!(stored.is_some(), "missing bounty {}", id);
            let b = stored.unwrap();
            prop_assert_eq!(&b.funder, &funders[expected_bounty.funder as usize]);
            prop_assert_eq!(&b.payee, &payees[expected_bounty.payee as usize]);
            prop_assert_eq!(b.amount, expected_bounty.amount);
            prop_assert_eq!(b.status, expected_bounty.status);
            prop_assert_eq!(
                b.artifact.clone(),
                expected_bounty.artifact.map(artifact_hash)
            );

            if b.status == Status::Open {
                open_sum += b.amount;
                prop_assert!(
                    !closed_snapshots.contains_key(&id),
                    "closed bounty {} reverted to Open",
                    id
                );
            } else if let Some(prev) = closed_snapshots.get(&id) {
                prop_assert_eq!(&b, prev, "closed bounty {} mutated", id);
            } else {
                closed_snapshots.insert(id, b);
            }
        }
        prop_assert_eq!(escrow_bal, open_sum, "escrow != open bounties sum");
        prop_assert_eq!(escrow.bounty(&(model.bounties.len() as u32)), None);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn token_conservation_and_closed_bounty_invariants_hold(
        ops in prop::collection::vec(op(), 1..40)
    ) {
        run(ops)?;
    }
}
