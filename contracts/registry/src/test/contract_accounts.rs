//! Contract accounts (DAOs, multisigs, timelocks) holding registry roles.
//!
//! In Soroban, when contract `C` invokes `DomeRegistry` and passes its own
//! address (`env.current_contract_address()`) as the role argument, the host
//! automatically authorizes `C.require_auth()` for that direct cross-contract
//! call — no `mock_all_auths` or root auth entry is required for `C` itself.
//! Conversely, if an intermediary contract `R` tries to call the registry
//! naming `C` without `C` authorizing the sub-invocation, the host traps.

use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    Address, BytesN, Env, IntoVal,
};

use super::{attestation_input, indicator_input};
use crate::{AttestationInput, DomeRegistry, DomeRegistryClient, Error, IndicatorInput};

fn unwrap_call<T, C, I: core::fmt::Debug>(
    res: Result<Result<T, C>, Result<Error, I>>,
) -> Result<T, Error> {
    match res {
        Ok(Ok(val)) => Ok(val),
        Ok(Err(_)) => panic!("unexpected value conversion error"),
        Err(Ok(err)) => Err(err),
        Err(Err(host_err)) => panic!("host trap: {host_err:?}"),
    }
}

/// Governance / role-holder contract that invokes `DomeRegistry` entrypoints
/// either as itself (`env.current_contract_address()`) or as a relay naming
/// another `actor` address.
#[contract]
pub struct RoleContract;

#[contractimpl]
impl RoleContract {
    pub fn propose(env: Env, registry: Address, input: IndicatorInput) -> Result<(), Error> {
        let me = env.current_contract_address();
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_propose(&me, &input))
    }

    pub fn approve(env: Env, registry: Address, hash: BytesN<32>) -> Result<(), Error> {
        let me = env.current_contract_address();
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_approve(&me, &hash))
    }

    pub fn retract(
        env: Env,
        registry: Address,
        hash: BytesN<32>,
        reason: BytesN<32>,
    ) -> Result<(), Error> {
        let me = env.current_contract_address();
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_retract(&me, &hash, &reason))
    }

    pub fn attest(env: Env, registry: Address, input: AttestationInput) -> Result<u32, Error> {
        let me = env.current_contract_address();
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_attest(&me, &input))
    }

    pub fn retract_attestation(
        env: Env,
        registry: Address,
        repo: BytesN<32>,
        index: u32,
        reason: BytesN<32>,
    ) -> Result<(), Error> {
        let me = env.current_contract_address();
        unwrap_call(
            DomeRegistryClient::new(&env, &registry)
                .try_retract_attestation(&me, &repo, &index, &reason),
        )
    }
    // --- Admin actions as self ---
    pub fn add_curator(env: Env, registry: Address, curator: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_add_curator(&curator))
    }

    pub fn remove_curator(env: Env, registry: Address, curator: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_remove_curator(&curator))
    }

    pub fn add_attester(env: Env, registry: Address, attester: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_add_attester(&attester))
    }

    pub fn remove_attester(env: Env, registry: Address, attester: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_remove_attester(&attester))
    }

    pub fn set_threshold(env: Env, registry: Address, threshold: u32) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_set_threshold(&threshold))
    }

    pub fn transfer_admin(env: Env, registry: Address, new_admin: Address) {
        DomeRegistryClient::new(&env, &registry).transfer_admin(&new_admin);
    }

    pub fn accept_admin(env: Env, registry: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_accept_admin())
    }

    pub fn cancel_admin_transfer(env: Env, registry: Address) -> Result<(), Error> {
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_cancel_admin_transfer())
    }

    // --- Relay / impersonation entrypoints (calling on behalf of `actor`) ---
    pub fn relay_propose(
        env: Env,
        registry: Address,
        actor: Address,
        input: IndicatorInput,
    ) -> Result<(), Error> {
        actor.require_auth();
        unwrap_call(DomeRegistryClient::new(&env, &registry).try_propose(&actor, &input))
    }

    pub fn impersonate_propose(env: Env, registry: Address, actor: Address, input: IndicatorInput) {
        // Deliberately omits `actor.require_auth()` and tries to act as `actor`.
        DomeRegistryClient::new(&env, &registry).propose(&actor, &input);
    }

    pub fn impersonate_approve(env: Env, registry: Address, actor: Address, hash: BytesN<32>) {
        DomeRegistryClient::new(&env, &registry).approve(&actor, &hash);
    }

    pub fn impersonate_attest(
        env: Env,
        registry: Address,
        actor: Address,
        input: AttestationInput,
    ) -> u32 {
        DomeRegistryClient::new(&env, &registry).attest(&actor, &input)
    }
}
fn grant_curator_with_admin_auth(
    env: &Env,
    registry: &DomeRegistryClient<'_>,
    admin: &Address,
    curator: &Address,
) {
    env.mock_auths(&[MockAuth {
        address: admin,
        invoke: &MockAuthInvoke {
            contract: &registry.address,
            fn_name: "add_curator",
            args: (curator.clone(),).into_val(env),
            sub_invokes: &[],
        },
    }]);
    registry.add_curator(curator);
    env.set_auths(&[]);
}

fn grant_attester_with_admin_auth(
    env: &Env,
    registry: &DomeRegistryClient<'_>,
    admin: &Address,
    attester: &Address,
) {
    env.mock_auths(&[MockAuth {
        address: admin,
        invoke: &MockAuthInvoke {
            contract: &registry.address,
            fn_name: "add_attester",
            args: (attester.clone(),).into_val(env),
            sub_invokes: &[],
        },
    }]);
    registry.add_attester(attester);
    env.set_auths(&[]);
}

#[test]
fn contract_curators_propose_approve_and_retract_via_invoker_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry_id = env.register(DomeRegistry, (&admin, 2u32));
    let registry = DomeRegistryClient::new(&env, &registry_id);

    let dao_a_id = env.register(RoleContract, ());
    let dao_b_id = env.register(RoleContract, ());
    let dao_a = RoleContractClient::new(&env, &dao_a_id);
    let dao_b = RoleContractClient::new(&env, &dao_b_id);

    grant_curator_with_admin_auth(&env, &registry, &admin, &dao_a_id);
    grant_curator_with_admin_auth(&env, &registry, &admin, &dao_b_id);

    // Zero mocked auths from this point on: all calls rely purely on Soroban
    // cross-contract invoker authorization.
    let ind = indicator_input(&env, 0x10);
    dao_a.propose(&registry_id, &ind);
    assert!(!registry.is_known_bad(&ind.hash));

    dao_b.approve(&registry_id, &ind.hash);
    assert!(registry.is_known_bad(&ind.hash));

    let reason = BytesN::from_array(&env, &[0x99; 32]);
    dao_a.retract(&registry_id, &ind.hash, &reason);
    assert!(!registry.is_known_bad(&ind.hash));
    assert_eq!(
        registry.indicator(&ind.hash).unwrap().retracted_by,
        Some(dao_a_id)
    );
}
#[test]
fn contract_attester_attests_and_retracts_own_attestation() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry_id = env.register(DomeRegistry, (&admin, 2u32));
    let registry = DomeRegistryClient::new(&env, &registry_id);

    let attester_id = env.register(RoleContract, ());
    let attester = RoleContractClient::new(&env, &attester_id);
    grant_attester_with_admin_auth(&env, &registry, &admin, &attester_id);

    let att = attestation_input(&env, 0x20, "clean");
    let idx = attester.attest(&registry_id, &att);
    assert_eq!(idx, 0);
    assert_eq!(registry.latest(&att.repo).unwrap().attester, attester_id);

    let reason = BytesN::from_array(&env, &[0x88; 32]);
    attester.retract_attestation(&registry_id, &att.repo, &idx, &reason);
    assert_eq!(
        registry.latest(&att.repo).unwrap().retracted_by,
        Some(attester_id)
    );
}

#[test]
fn contract_admin_executes_every_admin_role_action() {
    let env = Env::default();
    let dao_admin_id = env.register(RoleContract, ());
    let dao_admin = RoleContractClient::new(&env, &dao_admin_id);
    let registry_id = env.register(DomeRegistry, (&dao_admin_id, 2u32));
    let registry = DomeRegistryClient::new(&env, &registry_id);

    let c1 = env.register(RoleContract, ());
    let c2 = env.register(RoleContract, ());
    let c3 = env.register(RoleContract, ());
    let att_id = env.register(RoleContract, ());

    dao_admin.add_curator(&registry_id, &c1);
    dao_admin.add_curator(&registry_id, &c2);
    dao_admin.add_curator(&registry_id, &c3);
    dao_admin.set_threshold(&registry_id, &3);
    assert_eq!(registry.threshold(), 3);
    dao_admin.set_threshold(&registry_id, &2);
    dao_admin.remove_curator(&registry_id, &c3);
    assert!(!registry.is_curator(&c3));

    dao_admin.add_attester(&registry_id, &att_id);
    let att = attestation_input(&env, 0x21, "review");
    let idx = RoleContractClient::new(&env, &att_id).attest(&registry_id, &att);
    let reason = BytesN::from_array(&env, &[0x77; 32]);
    dao_admin.retract_attestation(&registry_id, &att.repo, &idx, &reason);
    dao_admin.remove_attester(&registry_id, &att_id);
    assert!(!registry.is_attester(&att_id));

    let next_dao_id = env.register(RoleContract, ());
    let next_dao = RoleContractClient::new(&env, &next_dao_id);
    dao_admin.transfer_admin(&registry_id, &next_dao_id);
    dao_admin.cancel_admin_transfer(&registry_id);
    assert_eq!(registry.pending_admin(), None);

    dao_admin.transfer_admin(&registry_id, &next_dao_id);
    next_dao.accept_admin(&registry_id);
    assert_eq!(registry.admin(), next_dao_id);
}
#[test]
fn non_role_contract_gets_role_errors_even_with_valid_invoker_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry_id = env.register(DomeRegistry, (&admin, 2u32));
    let registry = DomeRegistryClient::new(&env, &registry_id);

    let real_attester_id = env.register(RoleContract, ());
    grant_attester_with_admin_auth(&env, &registry, &admin, &real_attester_id);
    let att = attestation_input(&env, 0x30, "clean");
    let idx = RoleContractClient::new(&env, &real_attester_id).attest(&registry_id, &att);

    let outsider_id = env.register(RoleContract, ());
    let outsider = RoleContractClient::new(&env, &outsider_id);
    let ind = indicator_input(&env, 0x31);
    let reason = BytesN::from_array(&env, &[0x66; 32]);

    assert_eq!(
        outsider.try_propose(&registry_id, &ind),
        Err(Ok(Error::NotCurator))
    );
    assert_eq!(
        outsider.try_approve(&registry_id, &ind.hash),
        Err(Ok(Error::NotCurator))
    );
    assert_eq!(
        outsider.try_retract(&registry_id, &ind.hash, &reason),
        Err(Ok(Error::NotCurator))
    );
    assert_eq!(
        outsider.try_attest(&registry_id, &att),
        Err(Ok(Error::NotAttester))
    );
    assert_eq!(
        outsider.try_retract_attestation(&registry_id, &att.repo, &idx, &reason),
        Err(Ok(Error::NotAllowedToRetract))
    );
}

#[test]
fn contract_calling_on_behalf_of_another_contract_requires_nested_auth_tree() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry_id = env.register(DomeRegistry, (&admin, 2u32));
    let registry = DomeRegistryClient::new(&env, &registry_id);

    let curator_dao_id = env.register(RoleContract, ());
    let attester_dao_id = env.register(RoleContract, ());
    let relay_id = env.register(RoleContract, ());
    let relay = RoleContractClient::new(&env, &relay_id);

    grant_curator_with_admin_auth(&env, &registry, &admin, &curator_dao_id);
    grant_attester_with_admin_auth(&env, &registry, &admin, &attester_dao_id);

    let ind = indicator_input(&env, 0x40);
    let att = attestation_input(&env, 0x41, "block");

    // Impersonation without `curator_dao` / `attester_dao` auth is rejected.
    assert!(relay
        .try_impersonate_propose(&registry_id, &curator_dao_id, &ind)
        .is_err());
    assert!(relay
        .try_impersonate_approve(&registry_id, &curator_dao_id, &ind.hash)
        .is_err());
    assert!(relay
        .try_impersonate_attest(&registry_id, &attester_dao_id, &att)
        .is_err());
    assert!(relay
        .try_relay_propose(&registry_id, &curator_dao_id, &ind)
        .is_err());

    // Authorizing only the outer relay call (missing the nested registry sub_invoke) also fails.
    env.mock_auths(&[MockAuth {
        address: &curator_dao_id,
        invoke: &MockAuthInvoke {
            contract: &relay_id,
            fn_name: "relay_propose",
            args: (registry_id.clone(), curator_dao_id.clone(), ind.clone()).into_val(&env),
            sub_invokes: &[],
        },
    }]);
    assert!(relay
        .try_relay_propose(&registry_id, &curator_dao_id, &ind)
        .is_err());

    // Explicit nested auth tree including the registry `propose` sub-invocation succeeds.
    env.mock_auths(&[MockAuth {
        address: &curator_dao_id,
        invoke: &MockAuthInvoke {
            contract: &relay_id,
            fn_name: "relay_propose",
            args: (registry_id.clone(), curator_dao_id.clone(), ind.clone()).into_val(&env),
            sub_invokes: &[MockAuthInvoke {
                contract: &registry_id,
                fn_name: "propose",
                args: (curator_dao_id.clone(), ind.clone()).into_val(&env),
                sub_invokes: &[],
            }],
        },
    }]);
    relay.relay_propose(&registry_id, &curator_dao_id, &ind);
    assert!(registry.indicator(&ind.hash).is_some());
}
