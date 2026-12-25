#![cfg(test)]

extern crate std;
use std::vec;

use crate::test_harness::{create_mock_token, TestFixture};
use crate::types::{
    AgreementStatus, Milestone, MilestoneStatus, DEFAULT_DISPUTE_WINDOW, MAX_FEE_BPS,
};
use proptest::prelude::*;
use soroban_sdk::{
    testutils::{Address as _, EnvTestConfig, Ledger},
    Address, Env, String, Vec,
};

#[derive(Clone, Debug)]
enum Op {
    Fund,
    CancelUnfunded,
    CancelMutual,
    Submit(usize),
    Release(usize),
    Reject(usize),
    RaiseDispute { idx: usize, by_client: bool },
    ResolveDisputeValid { client_bps: u32 },
    ResolveDisputeInvalid { delta: i128 },
    AdvancePastDeadline,
    ClaimTimeoutRefund,
    AdvancePastDisputeWindow,
    ResolveDisputeTimeout,
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => Just(Op::Fund),
        1 => Just(Op::CancelUnfunded),
        1 => Just(Op::CancelMutual),
        4 => (0usize..6).prop_map(Op::Submit),
        4 => (0usize..6).prop_map(Op::Release),
        2 => (0usize..6).prop_map(Op::Reject),
        2 => (0usize..6, any::<bool>()).prop_map(|(idx, by_client)| Op::RaiseDispute { idx, by_client }),
        2 => (0u32..=10_000).prop_map(|client_bps| Op::ResolveDisputeValid { client_bps }),
        2 => prop_oneof![-500i128..=-1, 1i128..=500].prop_map(|delta| Op::ResolveDisputeInvalid { delta }),
        1 => Just(Op::AdvancePastDeadline),
        2 => Just(Op::ClaimTimeoutRefund),
        1 => Just(Op::AdvancePastDisputeWindow),
        2 => Just(Op::ResolveDisputeTimeout),
    ]
}

#[allow(clippy::too_many_arguments)]
fn assert_capital_conservation(
    client: &crate::contract::StrataFlowContractClient,
    token_client: &soroban_sdk::token::Client,
    contract_id: &Address,
    agreement_id: u64,
    client_addr: &Address,
    provider_addr: &Address,
    fee_recipient: &Address,
    initial_client_mint: i128,
    total_funded_expected: i128,
    total_released_expected: i128,
) {
    let agreement = client.get_agreement(&agreement_id);
    let contract_bal = token_client.balance(contract_id);
    let client_bal = token_client.balance(client_addr);
    let provider_bal = token_client.balance(provider_addr);
    let fee_bal = token_client.balance(fee_recipient);

    assert!(
        agreement.balance >= 0,
        "escrow balance must never be negative"
    );
    assert_eq!(
        contract_bal, agreement.balance,
        "contract custody balance must equal agreement.balance"
    );
    assert_eq!(
        client.get_remaining_escrow(&agreement_id),
        agreement.balance,
        "get_remaining_escrow must match agreement.balance"
    );

    // Core capital conservation invariant: total_released + remaining_balance == total_funded
    assert_eq!(
        total_released_expected + agreement.balance,
        total_funded_expected,
        "capital conservation violated: released ({total_released_expected}) + remaining ({}) != funded ({total_funded_expected})",
        agreement.balance
    );

    // Global token supply conservation across all participants + escrow custody
    assert_eq!(
        client_bal + provider_bal + fee_bal + contract_bal,
        initial_client_mint,
        "token supply conservation violated across client, provider, fee_recipient, and contract"
    );

    // Provider + fee recipient receipts equal cumulative payouts (milestone releases + arbiter provider split)
    let client_refunded = client_bal - (initial_client_mint - total_funded_expected);
    assert_eq!(
        (provider_bal + fee_bal) + client_refunded,
        total_released_expected,
        "participant net distributions must match total_released"
    );
}

fn execute_random_escrow_sequence(
    milestone_amounts: std::vec::Vec<i128>,
    fee_bps: u32,
    ops: std::vec::Vec<Op>,
) {
    let env = Env::new_with_config(EnvTestConfig {
        capture_snapshot_at_drop: false,
    });
    let fixture = TestFixture::new(&env);
    fixture
        .client
        .set_fee_config(&fee_bps, &fixture.fee_recipient);

    let token_admin_addr = Address::generate(&env);
    let (token_addr, token_client, token_admin) = create_mock_token(&env, &token_admin_addr);

    let client_addr = Address::generate(&env);
    let provider_addr = Address::generate(&env);
    let arbiter_addr = Address::generate(&env);

    let mut milestones = Vec::new(&env);
    let mut expected_total: i128 = 0;
    for amt in &milestone_amounts {
        expected_total += *amt;
        milestones.push_back(Milestone {
            description: String::from_str(&env, "Milestone deliverable"),
            amount: *amt,
            status: MilestoneStatus::Pending,
            proof_hash: String::from_str(&env, ""),
        });
    }

    let initial_mint = expected_total * 2;
    token_admin.mint(&client_addr, &initial_mint);

    let deadline = env.ledger().timestamp() + 86_400;
    let agreement_id = fixture.client.create_agreement(
        &client_addr,
        &provider_addr,
        &arbiter_addr,
        &token_addr,
        &milestones,
        &deadline,
    );

    let mut total_funded: i128 = 0;
    let mut total_released: i128 = 0;

    assert_capital_conservation(
        &fixture.client,
        &token_client,
        &fixture.contract_id,
        agreement_id,
        &client_addr,
        &provider_addr,
        &fixture.fee_recipient,
        initial_mint,
        total_funded,
        total_released,
    );

    apply_ops(
        &env,
        &fixture,
        &token_client,
        agreement_id,
        &client_addr,
        &provider_addr,
        initial_mint,
        &mut total_funded,
        &mut total_released,
        &ops,
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_ops(
    env: &Env,
    fixture: &TestFixture,
    token_client: &soroban_sdk::token::Client,
    agreement_id: u64,
    client_addr: &Address,
    provider_addr: &Address,
    initial_mint: i128,
    total_funded: &mut i128,
    total_released: &mut i128,
    ops: &[Op],
) {
    for op in ops {
        let before = fixture.client.get_agreement(&agreement_id);
        match op {
            Op::Fund => {
                if fixture
                    .client
                    .try_fund_agreement(&agreement_id, client_addr)
                    .is_ok()
                {
                    *total_funded += before.total_amount;
                }
            }
            Op::CancelUnfunded => {
                let _ = fixture.client.try_cancel_agreement(&agreement_id);
            }
            Op::CancelMutual => {
                if fixture
                    .client
                    .try_cancel_agreement_mutual(&agreement_id)
                    .is_ok()
                {
                    *total_released += before.balance;
                }
            }
            Op::Submit(idx) => {
                let m_idx = (*idx as u32) % before.milestones.len().max(1);
                let proof = String::from_str(env, "ipfs://QmPropProof");
                let _ = fixture
                    .client
                    .try_submit_milestone(&agreement_id, &m_idx, &proof);
            }
            Op::Release(idx) => {
                let m_idx = (*idx as u32) % before.milestones.len().max(1);
                if fixture
                    .client
                    .try_release_milestone(&agreement_id, &m_idx)
                    .is_ok()
                {
                    let amt = before.milestones.get(m_idx).unwrap().amount;
                    *total_released += amt;
                }
            }
            Op::Reject(idx) => {
                let m_idx = (*idx as u32) % before.milestones.len().max(1);
                let fb = String::from_str(env, "ipfs://QmFeedback");
                let _ = fixture
                    .client
                    .try_reject_milestone(&agreement_id, &m_idx, &fb);
            }
            Op::RaiseDispute { idx, by_client } => {
                let m_idx = (*idx as u32) % before.milestones.len().max(1);
                let caller = if *by_client {
                    client_addr
                } else {
                    provider_addr
                };
                let _ = fixture
                    .client
                    .try_raise_dispute(&agreement_id, &m_idx, caller);
            }
            other => apply_resolution_or_time_op(
                env,
                fixture,
                agreement_id,
                &before,
                total_released,
                other,
            ),
        }
        assert_capital_conservation(
            &fixture.client,
            token_client,
            &fixture.contract_id,
            agreement_id,
            client_addr,
            provider_addr,
            &fixture.fee_recipient,
            initial_mint,
            *total_funded,
            *total_released,
        );
    }
}

fn apply_resolution_or_time_op(
    env: &Env,
    fixture: &TestFixture,
    agreement_id: u64,
    before: &crate::types::Agreement,
    total_released: &mut i128,
    op: &Op,
) {
    match op {
        Op::ResolveDisputeValid { client_bps } => {
            let rem = before.balance;
            let client_amt = (rem * i128::from(*client_bps)) / 10_000;
            let provider_amt = rem - client_amt;
            if fixture
                .client
                .try_resolve_dispute(&agreement_id, &client_amt, &provider_amt)
                .is_ok()
            {
                assert_eq!(before.status, AgreementStatus::Disputed);
                *total_released += rem;
            }
        }
        Op::ResolveDisputeInvalid { delta } => {
            let rem = before.balance;
            let client_amt = (rem / 2).max(0);
            let bad_provider_amt = (rem - client_amt).saturating_add(*delta);
            // Any split that does not sum to exact remaining balance (or is negative) must fail
            if client_amt + bad_provider_amt != rem || bad_provider_amt < 0 {
                assert!(fixture
                    .client
                    .try_resolve_dispute(&agreement_id, &client_amt, &bad_provider_amt)
                    .is_err());
            }
        }
        Op::AdvancePastDeadline => {
            let target = before.deadline.saturating_add(120);
            env.ledger().with_mut(|l| {
                if l.timestamp < target {
                    l.timestamp = target;
                }
            });
        }
        Op::ClaimTimeoutRefund => {
            if fixture
                .client
                .try_claim_timeout_refund(&agreement_id)
                .is_ok()
            {
                *total_released += before.balance;
            }
        }
        Op::AdvancePastDisputeWindow => {
            env.ledger().with_mut(|l| {
                l.timestamp = l.timestamp.saturating_add(DEFAULT_DISPUTE_WINDOW + 60);
            });
        }
        Op::ResolveDisputeTimeout => {
            let res = fixture.client.try_resolve_dispute_timeout(&agreement_id);
            if res.is_ok() {
                *total_released += before.balance;
            }
        }
        _ => {}
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn prop_escrow_capital_conservation_across_random_lifecycle(
        milestones in prop::collection::vec(1i128..=10_000_000i128, 1..=6),
        fee_bps in 0u32..=MAX_FEE_BPS,
        ops in prop::collection::vec(op_strategy(), 1..=25),
    ) {
        execute_random_escrow_sequence(milestones, fee_bps, ops);
    }
}
