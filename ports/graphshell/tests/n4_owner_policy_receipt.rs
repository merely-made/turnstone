use graphshell_host::policy_projection::{render_n4_policy_receipt, run_n4_policy_scenario};

#[test]
fn committed_n4_receipt_matches_the_live_policy_scenario() {
    let root = std::env::temp_dir().join(format!("graphshell-n4-receipt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let receipt = run_n4_policy_scenario(&root).expect("scenario");
    let rendered = render_n4_policy_receipt(&receipt);

    assert_eq!(
        rendered,
        include_str!("fixtures/n4_owner_policy.html")
    );
    std::fs::remove_dir_all(root).expect("remove scratch");
}
