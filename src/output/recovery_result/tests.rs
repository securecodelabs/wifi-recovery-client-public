use super::*;
use serde_json::json;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/fixtures/result-v1.json")).unwrap()
}

fn text(value: &Value, details: bool) -> String {
    let mut output = Vec::new();
    render(value, details, &mut output).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn compact_and_detailed_reports_preserve_result_identity_and_distinguish_run_time() {
    let value = fixture();
    let compact = text(&value, false);
    for wanted in [
        "RECOVERED · Job 12345678",
        "1 of 1 records",
        "1h 1m",
        "25.0% tested",
        "\"Synthetic Lab\"",
        "\"ABCDEF12\"",
        "Verified",
    ] {
        assert!(compact.contains(wanted), "{compact}");
    }
    for hidden in [
        "4142434445463132",
        "Engine job",
        "Backend",
        "Remaining",
        "Est. end",
    ] {
        assert!(!compact.contains(hidden), "{compact}");
    }
    let detail = text(&value, true);
    for wanted in [
        "12345678-1234-4234-8234-123456789abc",
        "Password hex",
        "4142434445463132",
        "SSID hex",
        "Engine job",
        "Backend",
        "cpu",
        "Started (UTC)",
    ] {
        assert!(detail.contains(wanted), "{detail}");
    }
}

#[test]
fn passwords_use_exact_bytes_and_escape_controls_spaces_and_invalid_utf8() {
    let mut value = fixture();
    let found = &mut value["engine_result"]["matches"][0];
    found["password_display"] = json!("incorrect-display-value");
    found["password_hex"] = json!(hex::encode(" žodis12 "));
    found["ssid_hex"] = json!(hex::encode("Lab\n\u{1b}[31m"));
    let rendered = text(&value, false);
    assert!(rendered.contains("\" žodis12 \""));
    assert!(rendered.contains("Lab\\n\\u{1b}[31m"));
    assert!(!rendered.contains('\u{1b}'));
    assert!(!rendered.contains("incorrect-display-value"));
    value["engine_result"]["matches"][0]["password_hex"] = json!("ff61626364656667");
    assert!(text(&value, false).contains("hex:ff61626364656667 (non-UTF-8)"));
}

#[test]
fn partial_multiple_and_empty_results_do_not_claim_complete_recovery() {
    let mut value = fixture();
    value["state"] = json!("stopped");
    value["engine_result"]["total_records"] = json!(3);
    value["engine_result"]["recovered"] = json!(2);
    let second = value["engine_result"]["matches"][0].clone();
    value["engine_result"]["matches"]
        .as_array_mut()
        .unwrap()
        .push(second);
    let partial = text(&value, false);
    assert!(partial.starts_with("STOPPED"));
    assert!(partial.contains("2 of 3 records"));
    assert!(partial.contains("Match 2 of 2"));
    value["state"] = json!("exhausted");
    value["engine_result"]["recovered"] = json!(0);
    value["engine_result"]["matches"] = json!([]);
    let empty = text(&value, false);
    assert!(empty.starts_with("EXHAUSTED"));
    assert!(empty.contains("No passwords recovered."));
    assert!(!empty.contains("Verified"));
}

#[test]
fn invalid_bytes_are_rejected_before_human_output() {
    let mut value = fixture();
    value["engine_result"]["matches"][0]["ssid_hex"] = json!("not-hex");
    let mut output = Vec::new();
    assert!(render(&value, false, &mut output).is_err());
    assert!(output.is_empty());
}
