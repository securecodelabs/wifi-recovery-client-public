use super::*;
use serde_json::json;

fn running() -> Value {
    let mut value: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/job-v1.json")).unwrap();
    value["state"] = json!("running");
    value["search"]["runtime_seconds"] = json!(0);
    value["total_active_seconds"] = json!(186336.250881731);
    value["progress"] = json!({
        "stage":"recovering", "fresh":true, "sample_at_ms":100_000,
        "tested_candidates":123199553536_u64, "total_candidates":1099511627776_u64,
        "fraction":0.11204934120178224, "recovered_records":0, "total_records":1,
        "candidate_text":"1CAF43FFFF", "candidate_hex":"31434146343346464646",
        "candidates_per_second":661168.504069, "kh_per_second":661.169,
        "search_eta_seconds":1476646.1901570002
    });
    value
}

fn text(value: &Value) -> String {
    let mut bytes = Vec::new();
    render(value, &mut bytes, 112_000).unwrap();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn running_summary_keeps_candidate_and_human_units_without_diagnostics() {
    let result = text(&running());
    for wanted in [
        "RUNNING · Job 12345678",
        "11.2% complete",
        "0 of 1",
        "661k candidates/s average",
        "2d 3h 46m",
        "~17d 2h 11m",
        "Latest batch candidate: 1CAF43FFFF",
    ] {
        assert!(result.contains(wanted), "{result}");
    }
    for hidden in [
        "Resume",
        "Limits",
        "Hex:",
        "31434146343346464646",
        "Fraction",
        "Attempt",
        "Fresh:",
        "unknown",
        "123199553536",
    ] {
        assert!(!result.contains(hidden), "{result}");
    }
}

#[test]
fn stale_progress_suppresses_cached_speed_estimates_and_limit_remaining() {
    let mut value = running();
    value["progress"]["fresh"] = json!(false);
    value["progress"]["estimated_finish_at_ms"] = json!(1797638511000_u64);
    value["search"]["runtime_seconds"] = json!(3600);
    value["progress"]["runtime_remaining_seconds"] = json!(900);
    let result = text(&value);
    assert!(result.contains("last received 12s ago"), "{result}");
    assert!(result.contains("Latest batch candidate: 1CAF43FFFF"));
    assert!(result.contains("1h 0m runtime"));
    for hidden in ["Speed", "Remaining", "Est. end", "15m left", "Resume"] {
        assert!(!result.contains(hidden), "{result}");
    }
}

#[test]
fn queued_and_initializing_jobs_do_not_claim_delayed_updates_or_show_fake_rates() {
    let mut value: Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/job-v1.json")).unwrap();
    let queued = text(&value);
    assert!(!queued.contains("Updates delayed"));
    assert!(!queued.contains("Resume"));
    value["state"] = json!("running");
    value["progress"]["stage"] = json!("initializing_device");
    let waiting = text(&value);
    assert!(waiting.contains("Initializing device"));
    assert!(waiting.contains("Waiting for first update"));
    assert!(!waiting.contains("Updates delayed"));
    value["progress"]["fresh"] = json!(true);
    let fresh = text(&value);
    assert!(fresh.contains("Calculating..."));
    assert!(!fresh.contains("Est. end"));
}

#[test]
fn resume_and_result_hints_are_state_specific_and_errors_stay_prominent() {
    let mut value = running();
    for state in ["stopped", "interrupted", "limit_reached"] {
        value["state"] = json!(state);
        value["resume_available"] = json!(true);
        let result = text(&value);
        assert!(result.contains("wifi-recovery-client resume 12345678-"));
        assert!(!result.contains("Speed"));
        assert!(!result.contains("Est. end"));
    }
    value["resume_available"] = json!(false);
    value["resume_reason"] = json!("Checkpoint unavailable");
    assert!(text(&value).contains("Unavailable: Checkpoint unavailable"));
    value["state"] = json!("recovered");
    assert!(text(&value).contains("wifi-recovery-client result"));
    assert!(!text(&value).contains("Resume"));
    value["state"] = json!("failed");
    value["error"] = json!("Device lost\ncheck driver");
    let failed = text(&value);
    assert!(failed.lines().nth(1).unwrap().starts_with("Error"));
    assert!(failed.contains("Device lost\\ncheck driver"));
    assert!(failed.contains("--details"));
}

#[test]
fn configured_limits_and_incremental_lengths_remain_visible() {
    let mut value = running();
    value["search"] = json!({"pattern":"Home?d?d?d?d?d?d", "runtime_seconds":3600, "candidate_limit":10000000,
        "increment":true, "increment_min":8, "increment_max":10});
    value["progress"]["runtime_remaining_seconds"] = json!(1500);
    value["progress"]["candidate_limit_remaining"] = json!(5000000);
    let result = text(&value);
    assert!(result.contains("8–10 bytes (incremental)"));
    assert!(result.contains("1h 0m runtime (25m left)"));
    assert!(result.contains("10.0M candidates (5.0M left)"));
}

#[test]
fn candidate_text_escapes_control_characters_and_missing_numbers_are_not_zeroes() {
    let mut value = running();
    value["progress"]["candidate_text"] = json!("hello\u{1b}[31m\nworld");
    value["progress"]["candidates_per_second"] = Value::Null;
    value["progress"]["search_eta_seconds"] = json!(-1);
    value["progress"]["fraction"] = json!(2);
    let result = text(&value);
    assert!(result.contains("Latest batch candidate: hello\\u{1b}[31m\\nworld"));
    assert!(!result.contains('\u{1b}'));
    assert!(!result.contains("0 candidates/s"));
    assert!(!result.contains("200.0%"));
    assert!(result.contains("Calculating..."));
}
