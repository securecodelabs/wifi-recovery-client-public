use wifi_recovery_client::contract;

#[test]
fn accepts_shared_contract_and_rejects_unknown_state_or_invalid_uuid() {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/job-v2.json")).unwrap();
    let job = contract::job(&value).unwrap();
    assert_eq!(
        serde_json::to_value(&job.search.masks).unwrap()[0]["value"],
        "Home?d?d?d?d"
    );
    assert_eq!(job.state.watch_exit(), None);
    value["state"] = "unknown".into();
    assert!(contract::job(&value).is_err());
    value["state"] = "stopped".into();
    assert_eq!(contract::job(&value).unwrap().state.watch_exit(), Some(11));
    value["id"] = "wrong".into();
    assert!(contract::job(&value).is_err());
}

#[test]
fn result_validation_rejects_invalid_record_counts_and_unverified_passwords() {
    let id = uuid::Uuid::new_v4();
    let mut result = serde_json::json!({"contract":2,"job_id":id,"engine_result":{
        "schema":2,"total_records":1,"recovered":1,
        "matches":[{"verified":true,"password_hex":hex::encode("password")}]}});
    assert!(wifi_recovery_client::output::validate_result(&result, id).is_ok());
    for total in [10_000, 10_001, 100_000] {
        result["engine_result"]["total_records"] = total.into();
        assert!(wifi_recovery_client::output::validate_result(&result, id).is_ok());
    }
    for total in [0, 100_001] {
        result["engine_result"]["total_records"] = total.into();
        assert!(wifi_recovery_client::output::validate_result(&result, id).is_err());
    }
    result["engine_result"]["total_records"] = 1.into();
    result["engine_result"]["matches"][0]["verified"] = false.into();
    assert!(wifi_recovery_client::output::validate_result(&result, id).is_err());
}

#[test]
fn counters_preserve_u64_precision_and_reject_v1_numbers() {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/job-v2.json")).unwrap();
    value["search"]["candidate_offset"] = "9007199254740993".into();
    value["progress"]["tested_candidates"] = u64::MAX.to_string().into();
    assert_eq!(
        contract::job(&value).unwrap().progress.tested_candidates,
        Some(u64::MAX)
    );
    for bad in [
        serde_json::json!(9007199254740993_u64),
        serde_json::json!("18446744073709551616"),
        serde_json::json!("01"),
    ] {
        value["progress"]["tested_candidates"] = bad;
        assert!(contract::job(&value).is_err());
    }
}
