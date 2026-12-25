//! Runs the escrow against the real Dome Registry contract (registered
//! natively from the `dome-registry` crate) and a Stellar Asset Contract.

mod props;

use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, Event, IntoVal, Symbol,
};

use dome_registry::{
    DomeRegistry as Registry, DomeRegistryClient as RegistryClient, IndicatorInput,
};

use crate::{BountyEscrow, BountyEscrowClient, BountyReleased, Error, Status};

const AMOUNT: i128 = 1_000;

struct Setup<'a> {
    env: Env,
    registry: RegistryClient<'a>,
    curators: [Address; 2],
    escrow: BountyEscrowClient<'a>,
    token: TokenClient<'a>,
    funder: Address,
    payee: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();

    // A 2-of-2 registry, as on testnet.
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
    let funder = Address::generate(&env);
    StellarAssetClient::new(&env, &sac.address()).mint(&funder, &AMOUNT);

    let escrow_id = env.register(BountyEscrow, (&registry_id, &sac.address()));
    let escrow = BountyEscrowClient::new(&env, &escrow_id);
    let payee = Address::generate(&env);

    Setup {
        env,
        registry,
        curators,
        escrow,
        token,
        funder,
        payee,
    }
}

fn hash(env: &Env, seed: u8) -> BytesN<32> {
    BytesN::from_array(env, &[seed; 32])
}

/// Stands in for the SHA-256 of an inert fixture; no real sample is involved.
fn indicator(env: &Env, seed: u8) -> IndicatorInput {
    IndicatorInput {
        hash: hash(env, seed),
        kind: Symbol::new(env, "package"),
        campaign: Symbol::new(env, "demo"),
        evidence: hash(env, 0xee),
    }
}

/// Proposes and approves an indicator so it is `active` (2 of 2).
fn activate(s: &Setup, seed: u8) -> BytesN<32> {
    let i = indicator(&s.env, seed);
    s.registry.propose(&s.curators[0], &i);
    s.registry.approve(&s.curators[1], &i.hash);
    assert!(s.registry.is_known_bad(&i.hash));
    i.hash
}

#[test]
fn create_locks_the_funders_tokens() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);

    assert_eq!(id, 0);
    assert_eq!(s.token.balance(&s.funder), 0);
    assert_eq!(s.token.balance(&s.escrow.address), AMOUNT);
    let b = s.escrow.bounty(&id).unwrap();
    assert_eq!(b.status, Status::Open);
    assert_eq!(b.artifact, None);
    assert_eq!(s.escrow.registry(), s.registry.address);
}

#[test]
fn create_rejects_a_non_positive_amount() {
    let s = setup();
    for amount in [0, -1] {
        assert_eq!(
            s.escrow.try_create(&s.funder, &s.payee, &amount),
            Err(Ok(Error::InvalidAmount))
        );
    }
}

#[test]
fn release_pays_for_an_artifact_the_registry_does_not_list() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    let artifact = hash(&s.env, 1);

    s.escrow.release(&id, &artifact);

    // Events and auths cover the last top-level call, so check them first.
    let expected = BountyReleased {
        id,
        artifact: artifact.clone(),
    }
    .to_xdr(&s.env, &s.escrow.address);
    assert!(s.env.events().all().events().contains(&expected));
    assert_eq!(s.env.auths()[0].0, s.funder);
    assert_eq!(s.token.balance(&s.payee), AMOUNT);
    assert_eq!(s.token.balance(&s.escrow.address), 0);
    let b = s.escrow.bounty(&id).unwrap();
    assert_eq!(b.status, Status::Released);
    assert_eq!(b.artifact, Some(artifact));
}

#[test]
fn release_refuses_a_known_bad_artifact_and_keeps_the_funds() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    let bad = activate(&s, 2);

    assert_eq!(
        s.escrow.try_release(&id, &bad),
        Err(Ok(Error::KnownBadArtifact))
    );
    assert_eq!(s.token.balance(&s.payee), 0);
    assert_eq!(s.token.balance(&s.escrow.address), AMOUNT);
    assert_eq!(s.escrow.bounty(&id).unwrap().status, Status::Open);

    // A clean build of the deliverable can still be paid for.
    s.escrow.release(&id, &hash(&s.env, 3));
    assert_eq!(s.token.balance(&s.payee), AMOUNT);
}

#[test]
fn an_indicator_still_waiting_for_approvals_does_not_block() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    let i = indicator(&s.env, 4);
    s.registry.propose(&s.curators[0], &i); // 1 of 2

    s.escrow.release(&id, &i.hash);
    assert_eq!(s.token.balance(&s.payee), AMOUNT);
}

#[test]
fn a_retracted_indicator_no_longer_blocks() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    let h = activate(&s, 5);
    s.registry.retract(&s.curators[0], &h, &hash(&s.env, 0xaa));

    s.escrow.release(&id, &h);
    assert_eq!(s.token.balance(&s.payee), AMOUNT);
}

#[test]
fn release_without_the_funders_signature_fails() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    let artifact = hash(&s.env, 6);

    s.env.set_auths(&[]);
    assert!(s.escrow.try_release(&id, &artifact).is_err());

    // Signed by the payee instead of the funder.
    s.env.mock_auths(&[MockAuth {
        address: &s.payee,
        invoke: &MockAuthInvoke {
            contract: &s.escrow.address,
            fn_name: "release",
            args: (id, artifact.clone()).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    assert!(s.escrow.try_release(&id, &artifact).is_err());
    assert_eq!(s.token.balance(&s.escrow.address), AMOUNT);
}

#[test]
fn refund_returns_the_tokens_to_the_funder() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);

    s.escrow.refund(&id);

    assert_eq!(s.env.auths()[0].0, s.funder);
    assert_eq!(s.token.balance(&s.funder), AMOUNT);
    assert_eq!(s.escrow.bounty(&id).unwrap().status, Status::Refunded);
}

#[test]
fn refund_without_the_funders_signature_fails() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);

    s.env.set_auths(&[]);
    assert!(s.escrow.try_refund(&id).is_err());

    s.env.mock_auths(&[MockAuth {
        address: &s.payee,
        invoke: &MockAuthInvoke {
            contract: &s.escrow.address,
            fn_name: "refund",
            args: (id,).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    assert!(s.escrow.try_refund(&id).is_err());
    assert_eq!(s.token.balance(&s.escrow.address), AMOUNT);
}

#[test]
fn a_closed_or_unknown_bounty_cannot_be_released_or_refunded() {
    let s = setup();
    let id = s.escrow.create(&s.funder, &s.payee, &AMOUNT);
    s.escrow.release(&id, &hash(&s.env, 7));

    assert_eq!(
        s.escrow.try_release(&id, &hash(&s.env, 7)),
        Err(Ok(Error::BountyClosed))
    );
    assert_eq!(s.escrow.try_refund(&id), Err(Ok(Error::BountyClosed)));
    assert_eq!(
        s.escrow.try_release(&99, &hash(&s.env, 7)),
        Err(Ok(Error::BountyNotFound))
    );
    assert_eq!(s.escrow.try_refund(&99), Err(Ok(Error::BountyNotFound)));
}

#[test]
fn bounty_ids_count_up() {
    let s = setup();
    StellarAssetClient::new(&s.env, &s.token.address).mint(&s.funder, &AMOUNT);
    assert_eq!(s.escrow.create(&s.funder, &s.payee, &500), 0);
    assert_eq!(s.escrow.create(&s.funder, &s.payee, &500), 1);
    assert_eq!(s.escrow.bounty(&2), None);
}

/// Same check against the registry's built Wasm, which goes through the real
/// contract ABI the way a deployed registry would. Runs under `make test-wasm`
/// (which sets `DOME_REGISTRY_WASM`) and is skipped otherwise.
#[test]
fn release_checks_the_registry_wasm() {
    let Ok(path) = std::env::var("DOME_REGISTRY_WASM") else {
        std::println!("skipped: DOME_REGISTRY_WASM not set");
        return;
    };
    let wasm = std::fs::read(path).expect("read DOME_REGISTRY_WASM");
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let registry_id = env.register(wasm.as_slice(), (&admin, 2u32));
    let registry = RegistryClient::new(&env, &registry_id);
    let (c1, c2) = (Address::generate(&env), Address::generate(&env));
    registry.add_curator(&c1);
    registry.add_curator(&c2);
    let bad = indicator(&env, 8);
    registry.propose(&c1, &bad);
    registry.approve(&c2, &bad.hash);

    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let funder = Address::generate(&env);
    StellarAssetClient::new(&env, &sac.address()).mint(&funder, &AMOUNT);
    let escrow = BountyEscrowClient::new(
        &env,
        &env.register(BountyEscrow, (&registry_id, &sac.address())),
    );
    let payee = Address::generate(&env);
    let id = escrow.create(&funder, &payee, &AMOUNT);

    assert_eq!(
        escrow.try_release(&id, &bad.hash),
        Err(Ok(Error::KnownBadArtifact))
    );
    escrow.release(&id, &hash(&env, 9));
    assert_eq!(
        TokenClient::new(&env, &sac.address()).balance(&payee),
        AMOUNT
    );
}
