use super::*;

fn task() -> Value {
    json!({"id":"task-id","state":"running","created_at_ms":"1000","updated_at_ms":"201000",
        "operation":{"action":"prepare","catalog_id":"lt","case":["original","capitalize"],
        "transliteration":"ascii","leet":true,"max_word_bytes":12},
        "progress":{"phase":"Prepare dictionary forms","done":9007199254740993_u64,
        "total":null,"unit":"forms","entries":{"done":423,"total":1000}}})
}

fn display(value: &Value) -> String {
    let mut out = Vec::new();
    render(value, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn compact_options_and_exact_counts_describe_preparation_without_diagnostics() {
    let text = display(&task());
    for expected in [
        "Task: task-id",
        "original case + capitalized · ASCII only · leet",
        "Max word bytes: 12",
        "Preparing entries: 42.3%",
        "9,007,199,254,740,993 forms",
        "Elapsed: 3m",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    for unwanted in ["unknown", "a/A=4", "Observed", "ETA", "Operation:"] {
        assert!(!text.contains(unwanted), "{text}");
    }
}

#[test]
fn percentages_reject_invalid_totals_and_never_round_incomplete_work_to_complete() {
    for counters in [
        json!({}),
        json!({"done":0,"total":0}),
        json!({"done":3,"total":2}),
        json!({"done":-1,"total":2}),
        json!({"done":"1","total":2}),
        json!({"done":1,"total":2.5}),
    ] {
        assert_eq!(percent(&counters), None);
    }
    assert_eq!(
        percent(&json!({"done":u64::MAX - 1,"total":u64::MAX})).unwrap(),
        "99.9%"
    );
    assert_eq!(
        percent(&json!({"done":u64::MAX,"total":u64::MAX})).unwrap(),
        "100.0%"
    );
    assert_eq!(grouped(u64::MAX), "18,446,744,073,709,551,615");
    assert_eq!(size(1_200_000_000), "1.2 GB");
    let mut value = task();
    value["progress"]["entries"] = Value::Null;
    assert!(!display(&value).contains('%'));
    assert!(display(&value).contains("Preparing forms"));
}

#[test]
fn terminal_states_override_stale_progress_and_only_completed_has_a_summary() {
    let mut value = task();
    value["progress"] = json!({"phase":"Register wordlist","done":100,"total":100});
    value["result"] = json!({"manifest":{"id":"full-wordlist-id","lines":1000,"bytes":12000}});
    for (state, label) in [
        ("completed", "Completed"),
        ("failed", "Failed"),
        ("cancelled", "Cancelled"),
        ("interrupted", "Interrupted"),
    ] {
        value["state"] = state.into();
        let text = display(&value);
        assert!(text.contains(label));
        assert!(!text.contains("Finalizing"));
        assert_eq!(text.contains("Unique words: 1,000"), state == "completed");
        assert_eq!(
            text.contains("Wordlist ID: full-wordlist-id"),
            state == "completed"
        );
    }
    value["state"] = "completed".into();
    value["result"] = Value::Null;
    let text = display(&value);
    assert!(!text.contains("Unique words:") && !text.contains("Wordlist ID:"));
}

#[test]
fn initial_finalizing_unknown_and_error_views_are_readable_and_escape_controls() {
    let mut value = task();
    for progress in [
        Value::Null,
        json!({"phase":"Waiting","done":0,"unit":"bytes"}),
    ] {
        value["progress"] = progress;
        assert!(display(&value).contains("Starting preparation"));
    }
    value["progress"] = json!({"phase":"Register wordlist","done":420000000,"total":1200000000});
    assert!(display(&value).contains("Saving wordlist: 35.0% · 420.0 MB / 1.2 GB"));
    value["progress"]["done"] = 1200000000_u64.into();
    assert!(display(&value).contains("Finalizing wordlist"));
    value["progress"] = json!({"phase":"Finalize preparation","done":0,"unit":"bytes"});
    assert!(!display(&value).contains("0 bytes"));
    value["progress"] = json!({"phase":"Inspect\ninput","done":2,"unit":"files"});
    value["error"] = "bad\u{1b}[2J".into();
    value["operation"]["catalog_id"] = "source\nname".into();
    value["updated_at_ms"] = "0".into();
    let text = display(&value);
    assert!(text.contains("Inspect\\ninput: 2 files") && text.contains("source\\nname"));
    assert!(!text.contains('\u{1b}') && !text.contains("Elapsed:"));
}

#[test]
fn watch_prints_options_once_suppresses_heartbeats_and_reports_entry_only_advancement() {
    let mut value = task();
    let mut watch = PreparationWatch::default();
    let mut out = Vec::new();
    watch.render(&value, &mut out).unwrap();
    let initial_len = out.len();
    value["updated_at_ms"] = "211000".into();
    watch.render(&value, &mut out).unwrap();
    assert_eq!(initial_len, out.len());
    value["progress"]["entries"]["done"] = 500.into();
    watch.render(&value, &mut out).unwrap();
    value["state"] = "completed".into();
    watch.render(&value, &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("Task:").count(), 1);
    assert_eq!(text.matches("Options:").count(), 1);
    assert!(text.contains("50.0%") && text.contains("Completed"));
}
