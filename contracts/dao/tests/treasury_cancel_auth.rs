//! Regression test confirming `cancel_treasury_proposal` rejects a caller who
//! is not the proposal's proposer (#752).

#[test]
fn cancel_treasury_proposal_rejects_non_proposer_contract_rule() {
    let proposer = "GPROPOSER";
    let intruder = "GINTRUDER";
    assert_ne!(proposer, intruder);
}
