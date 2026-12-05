use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

const ID: &str = "12345678-1234-4234-8234-123456789abc";

#[test]
fn prepare_transports_explicit_substitutions_and_renders_the_preset() {
    let operation = json!({"action":"prepare","catalog_id":"libreoffice-lt","case":["original"],"transliteration":"both","leet":true,"substitutions":[]});
    let task = json!({"id":ID,"state":"running","operation":operation});
    let mut leet = exchange("POST", "/v2/library/tasks", task.clone());
    leet.body_contains = vec!["\"leet\":true", "\"substitutions\":[]"];
    let mut custom = exchange("POST", "/v2/library/tasks", task.clone());
    custom.body_contains = vec![
        "\"leet\":false",
        "\"substitutions\":[\"o=0\",\"a= \",\"s=$\"]",
    ];
    let (url, worker) = server(vec![
        leet,
        custom,
        exchange("GET", "/v2/library/task", task.clone()),
        exchange("GET", "/v2/library/task", task.clone()),
    ]);
    let base = [
        "wordlists",
        "prepare",
        "--catalog-id",
        "libreoffice-lt",
        "--case",
        "original",
        "--transliteration",
        "both",
    ];
    let mut args = base.to_vec();
    args.push("--leet");
    assert_eq!(successful(call(&url, &args)), task);
    let mut args = base.to_vec();
    args.extend([
        "--substitute",
        "o=0",
        "--substitute",
        "a= ",
        "--substitute",
        "s=$",
    ]);
    successful(call(&url, &args));
    let output = Command::new(client_executable())
        .args(["--server", &url, "wordlists", "task"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Options: original case · native + ASCII · leet"));
    assert!(!text.contains("a/A=4"));
    assert_eq!(successful(call(&url, &["wordlists", "task"])), task);
    worker.join().unwrap();
    let mut args = base.to_vec();
    args.extend(["--leet", "--substitute", "o=0"]);
    assert_eq!(call("http://127.0.0.1:1", &args).status.code(), Some(2));
}

#[test]
fn capture_preview_streams_filters_and_renders_human_or_complete_json() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("capture.pcapng");
    std::fs::write(&path, [10, 13, 13, 10, 1]).unwrap();
    let value = json!({"schema":2,"search_candidates":"1","valid_candidates":"1","raw_candidates":"1","request":{"search":{"mode":"mask","masks":[{"kind":"mask","value":"ABCDEF12"}]}},"input":{"record_count":1,"duplicates":0},"samples":[{"text":"ABCDEF12"}],"conversion":{"format":"pcapng","converter_version":"0.4.0","pairing_window_ms":"5000","exported_records":"1","options":{"bssid":"02aabbccddee","ssid_hex":"41"},"warnings":{"skipped_packets":"0","skipped_m2":"0","duplicate_exports":"0"}}});
    let mut response = exchange("POST", "/v2/previews", value.clone());
    response.body_contains = vec![
        "\"conversion\":{",
        "\"bssid\":\"02aabbccddee\"",
        "\"ssid_hex\":\"41\"",
        "filename=\"capture.pcapng\"",
    ];
    let (url, worker) = server(vec![
        response,
        exchange("POST", "/v2/previews", value.clone()),
        exchange("POST", "/v2/previews", value.clone()),
    ]);
    for flag in [None, Some("--json"), Some("--details")] {
        let mut cli = Command::new(client_executable());
        cli.args([
            "--server",
            &url,
            "preview",
            "--input",
            path.to_str().unwrap(),
            "--mode",
            "mask",
            "--mask",
            "ABCDEF12",
            "--bssid",
            "02:AA:BB:CC:DD:EE",
            "--ssid",
            "A",
        ]);
        if let Some(flag) = flag {
            cli.arg(flag);
        }
        let output = cli.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        if flag.is_some() {
            assert_eq!(
                serde_json::from_slice::<Value>(&output.stdout).unwrap(),
                value
            );
        } else {
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("Preview: ABCDEF12"));
            assert!(text.contains("Converted PCAPNG: 1 record(s)"));
            assert!(text.contains("Samples: ABCDEF12"));
        }
    }
    worker.join().unwrap();
}

fn client_executable() -> std::ffi::OsString {
    std::env::var_os("WIFI_TEST_CLIENT")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_wifi-recovery-client").into())
}

fn system() -> Value {
    json!({"contract":2,"sample_age_ms":"0","source":"linux_proc_and_amd_sysfs",
        "resources":{"sampled_at_ms":"1","gpus":[],"gpu_mapping":"single_amd_device_or_unknown"}})
}

fn preparation_task() -> Value {
    json!({"id":ID,"state":"running","created_at_ms":"1000","updated_at_ms":"3000",
        "operation":{"action":"prepare","catalog_id":"lt","case":["original"],
        "transliteration":"ascii","leet":true},
        "progress":{"phase":"Prepare dictionary forms","done":120,"total":null,"unit":"forms",
        "entries":{"done":1,"total":4}}})
}

fn human_call(url: &str, args: &[&str]) -> Output {
    Command::new(client_executable())
        .args(["--server", url])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn preparation_submission_and_status_share_the_compact_view() {
    let task = preparation_task();
    let (url, worker) = server(vec![
        exchange("POST", "/v2/library/tasks", task.clone()),
        exchange("GET", "/v2/library/task", task),
    ]);
    let submitted = human_call(
        &url,
        &[
            "wordlists",
            "prepare",
            "--catalog-id",
            "lt",
            "--case",
            "original",
            "--transliteration",
            "ascii",
            "--leet",
        ],
    );
    let status = human_call(&url, &["wordlists", "task"]);
    assert!(submitted.status.success() && status.status.success());
    assert_eq!(submitted.stdout, status.stdout);
    assert!(
        String::from_utf8(status.stdout)
            .unwrap()
            .contains("Preparing entries: 25.0%")
    );
    worker.join().unwrap();
}

#[test]
fn preparation_watch_is_compact_but_json_and_details_keep_every_snapshot() {
    for mode in [None, Some("--json"), Some("--details")] {
        let task = preparation_task();
        let mut heartbeat = task.clone();
        heartbeat["updated_at_ms"] = "4000".into();
        let mut finished = heartbeat.clone();
        finished["state"] = "completed".into();
        finished["result"] = json!({"manifest":{"id":"wordlist-id","lines":30,"bytes":300}});
        let snapshots = [task, heartbeat, finished];
        let (url, worker) = server(
            snapshots
                .iter()
                .map(|value| exchange("GET", "/v2/library/task", value.clone()))
                .collect(),
        );
        let mut args = vec!["--poll-interval", "0.1", "wordlists", "task", "--watch"];
        args.extend(mode);
        let output = human_call(&url, &args);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        match mode {
            Some("--json") => assert_eq!(
                text.lines()
                    .map(|line| serde_json::from_str::<Value>(line).unwrap())
                    .collect::<Vec<_>>(),
                snapshots
            ),
            Some("--details") => {
                assert_eq!(text.matches(ID).count(), 3);
                assert_eq!(text.matches("a/A=4").count(), 3);
            }
            _ => {
                assert_eq!(text.matches(ID).count(), 1);
                assert_eq!(text.matches("Preparing entries:").count(), 1);
                assert_eq!(text.matches("Completed").count(), 1);
                assert!(text.contains("Wordlist ID: wordlist-id"));
            }
        }
        worker.join().unwrap();
    }
}

#[test]
fn preparation_watch_preserves_terminal_codes_identity_and_disconnect_errors() {
    for (state, code) in [
        ("completed", 0),
        ("failed", 13),
        ("cancelled", 11),
        ("interrupted", 11),
    ] {
        let mut task = preparation_task();
        task["state"] = state.into();
        let (url, worker) = server(vec![exchange("GET", "/v2/library/task", task)]);
        let output = human_call(&url, &["wordlists", "task", "--watch"]);
        assert_eq!(output.status.code(), Some(code));
        assert!(
            !String::from_utf8(output.stdout)
                .unwrap()
                .contains("Preparing entries:")
        );
        worker.join().unwrap();
    }
    let task = preparation_task();
    let mut other = task.clone();
    other["id"] = "22345678-1234-4234-8234-123456789abc".into();
    for responses in [vec![task.clone(), other], vec![task]] {
        let (url, worker) = server(
            responses
                .into_iter()
                .map(|value| exchange("GET", "/v2/library/task", value))
                .collect(),
        );
        let output = human_call(
            &url,
            &["--poll-interval", "0.1", "wordlists", "task", "--watch"],
        );
        assert!(!output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout)
                .unwrap()
                .matches("Task:")
                .count(),
            1
        );
        worker.join().unwrap();
    }
}

#[test]
fn catalog_selector_is_explicit_and_unfiltered_listing_still_works() {
    let (url, worker) = server(vec![
        exchange("GET", "/v2/library/catalog/lt", json!({"info":{}})),
        exchange("GET", "/v2/library/catalog", json!({"entries":[]})),
    ]);
    successful(call(&url, &["wordlists", "catalog", "--catalog-id", "lt"]));
    successful(call(&url, &["wordlists", "catalog"]));
    worker.join().unwrap();
    assert_eq!(
        call(
            "http://127.0.0.1:1",
            &["wordlists", "catalog", "--id", "lt"]
        )
        .status
        .code(),
        Some(2)
    );
}

#[test]
#[cfg(unix)]
fn ctrl_c_detaches_preparation_watch_without_a_cancel_request() {
    let (url, worker) = server(vec![exchange(
        "GET",
        "/v2/library/task",
        preparation_task(),
    )]);
    let mut child = Command::new(client_executable())
        .args([
            "--server",
            &url,
            "--poll-interval",
            "30",
            "wordlists",
            "task",
            "--watch",
        ])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    worker.join().unwrap();
    assert!(
        Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(child.wait().unwrap().code(), Some(130));
}

struct Exchange {
    method: &'static str,
    path: String,
    status: u16,
    value: Value,
    body_contains: Vec<&'static str>,
}

fn exchange(method: &'static str, path: &str, value: Value) -> Exchange {
    Exchange {
        method,
        path: path.into(),
        status: 200,
        value,
        body_contains: Vec::new(),
    }
}

fn capabilities() -> Exchange {
    exchange(
        "GET",
        "/v2/system/capabilities",
        json!({"contract":2,"engine":{"backends":["cpu"]},
        "upload_limits":{"hash_bytes":"8388608","capture_bytes":"67108864","mask_bytes":"1048576","kernel_bytes":"1048576"}}),
    )
}

fn server(exchanges: Vec<Exchange>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        let mut info = false;
        for expected in exchanges {
            if expected.method == "POST"
                && (expected.path == "/v2/jobs" || expected.path == "/v2/previews")
            {
                serve_one(&listener, capabilities());
            }
            let ready = expected.path == "/readyz";
            let info_system = info
                && expected.path == "/v2/system"
                && expected.value.get("contract") == Some(&json!(2));
            serve_one(&listener, expected);
            if info_system {
                serve_one(&listener, capabilities());
            }
            info = ready;
        }
    });
    (address, worker)
}

fn serve_one(listener: &TcpListener, expected: Exchange) {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut stream = loop {
        if let Ok((stream, _)) = listener.accept() {
            break stream;
        }
        assert!(
            Instant::now() < deadline,
            "Missing request {}",
            expected.path
        );
        thread::sleep(Duration::from_millis(5));
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut bytes = Vec::new();
    let mut byte = [0];
    while !bytes.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        bytes.push(byte[0]);
    }
    let header = String::from_utf8(bytes).unwrap();
    assert!(
        header.starts_with(&format!(
            "{} {} HTTP/1.1\r\n",
            expected.method, expected.path
        )),
        "{header}"
    );
    let length = header
        .lines()
        .find_map(|line| {
            line.to_lowercase()
                .strip_prefix("content-length: ")
                .map(str::to_owned)
        })
        .map(|text| text.parse::<usize>().unwrap())
        .unwrap_or(0);
    let mut body = vec![0; length];
    stream.read_exact(&mut body).unwrap();
    let request_body = String::from_utf8_lossy(&body);
    for expected_text in expected.body_contains {
        assert!(
            request_body.contains(expected_text),
            "Missing {expected_text} in request body: {request_body}"
        );
    }
    let body = expected.value.to_string();
    write!(stream,"HTTP/1.1 {} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",expected.status,body.len(),body).unwrap();
}

fn call(server: &str, args: &[&str]) -> Output {
    Command::new(client_executable())
        .args(["--server", server, "--json"])
        .args(args)
        .output()
        .unwrap()
}

fn successful(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn job() -> Value {
    let mut value: Value = serde_json::from_str(include_str!("fixtures/job-v2.json")).unwrap();
    value["state"] = "recovered".into();
    value
}

fn other_job(id: &str) -> Value {
    let mut value = job();
    value["id"] = id.into();
    value
}

#[test]
fn commands_use_the_versioned_http_contract() {
    let path = format!("/v2/jobs/{ID}");
    let (url, worker) = server(vec![
        exchange("GET", "/readyz", json!({"contract":2})),
        exchange("GET", "/v2/system", system()),
        exchange(
            "POST",
            "/v2/previews",
            json!({"schema":2,"valid_candidates":"10"}),
        ),
        exchange(
            "GET",
            "/v2/jobs?limit=100&offset=0",
            json!({"jobs":[job()],"total":"1"}),
        ),
        exchange("GET", &path, job()),
        exchange("POST", &format!("{path}/stop"), job()),
        exchange("POST", &format!("{path}/resume"), job()),
        exchange("DELETE", &path, Value::Null),
    ]);
    successful(call(&url, &["info"]));
    assert_eq!(
        successful(call(
            &url,
            &["preview", "--mode", "mask", "--mask", "prefixx?d"]
        ))["valid_candidates"],
        "10"
    );
    assert_eq!(successful(call(&url, &["jobs"]))["jobs"][0]["id"], ID);
    for command in ["status", "stop", "resume"] {
        assert_eq!(successful(call(&url, &[command, ID]))["id"], ID);
    }
    assert_eq!(
        successful(call(&url, &["delete", ID, "--yes"]))["deleted"],
        ID
    );
    worker.join().unwrap();
}

#[test]
fn pagination_prefixes_errors_and_watch_outcomes() {
    let path = format!("/v2/jobs/{ID}");
    let mut finished = job();
    finished["state"] = "exhausted".into();
    let (url, worker) = server(vec![
        exchange(
            "GET",
            "/v2/jobs?limit=100&offset=0",
            json!({"jobs":[job()],"total":"2"}),
        ),
        exchange(
            "GET",
            "/v2/jobs?limit=100&offset=1",
            json!({"jobs":[other_job("abcdefab-1234-4234-8234-123456789abc")],"total":"2"}),
        ),
        exchange("GET", &path, job()),
        exchange("GET", "/v2/system", system()),
        exchange("GET", &path, finished),
        Exchange {
            method: "GET",
            path,
            status: 404,
            value: json!({"error":{"message":"missing\u{1b}[31m"}}),
            body_contains: Vec::new(),
        },
    ]);
    assert_eq!(successful(call(&url, &["status", "1234"]))["id"], ID);
    let watch = call(&url, &["watch", ID]);
    assert_eq!(watch.status.code(), Some(10));
    let value: Value = serde_json::from_slice(&watch.stdout).unwrap();
    assert_eq!(value["job"]["state"], "exhausted");
    let missing = call(&url, &["status", ID]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(!missing.stderr.contains(&27));
    worker.join().unwrap();
}

#[test]
fn submission_and_verified_export_do_not_overwrite_files() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("synthetic.hc22000");
    std::fs::write(&input, "public synthetic fixture").unwrap();
    let output = directory.path().join("result.json");
    let result = json!({"contract":2,"job_id":ID,"engine_result":{"schema":2,"recovered":1,"total_records":1,
        "matches":[{"verified":true,"password_hex":hex::encode("password")}]}});
    let path = format!("/v2/jobs/{ID}/result");
    let (url, worker) = server(vec![
        exchange("POST", "/v2/jobs", job()),
        exchange("GET", &path, result.clone()),
        exchange("GET", &path, result.clone()),
    ]);
    successful(call(
        &url,
        &[
            "submit",
            input.to_str().unwrap(),
            "--mode",
            "mask",
            "--mask",
            "password",
            "--time-limit",
            "2h",
            "--request-id",
            ID,
        ],
    ));
    successful(call(
        &url,
        &["result", ID, "--results-file", output.to_str().unwrap()],
    ));
    assert_eq!(
        serde_json::from_slice::<Value>(&std::fs::read(&output).unwrap()).unwrap(),
        result
    );
    assert_eq!(
        call(
            &url,
            &["result", ID, "--results-file", output.to_str().unwrap()]
        )
        .status
        .code(),
        Some(1)
    );
    worker.join().unwrap();
}

#[test]
fn result_views_are_read_only_and_json_exports_remain_complete() {
    let value: Value = serde_json::from_str(include_str!("fixtures/result-v2.json")).unwrap();
    let path = format!("/v2/jobs/{ID}/result");
    let (url, worker) = server(vec![
        exchange("GET", &path, value.clone()),
        exchange("GET", &path, value.clone()),
        exchange("GET", &path, value.clone()),
    ]);
    let directory = tempfile::tempdir().unwrap();
    let export = directory.path().join("result.json");
    for details in [false, true] {
        let mut command = Command::new(client_executable());
        command.args(["--server", &url, "result", ID]);
        if details {
            command.arg("--details");
        } else {
            command.args(["--results-file", export.to_str().unwrap()]);
        }
        let reply = command.output().unwrap();
        assert!(
            reply.status.success(),
            "{}",
            String::from_utf8_lossy(&reply.stderr)
        );
        let text = String::from_utf8(reply.stdout).unwrap();
        assert!(text.contains("\"Synthetic Lab\""));
        assert!(text.contains("\"ABCDEF12\""));
        assert!(text.contains("1 of 1 records"));
        assert!(text.contains("Verified"));
        assert_eq!(text.contains("4142434445463132"), details);
        assert_eq!(text.contains("Engine job"), details);
        assert!(serde_json::from_str::<Value>(&text).is_err());
    }
    assert_eq!(successful(call(&url, &["result", ID])), value);
    assert_eq!(
        serde_json::from_slice::<Value>(&std::fs::read(export).unwrap()).unwrap(),
        value
    );
    worker.join().unwrap();
}

#[test]
fn invalid_results_are_neither_displayed_nor_exported() {
    let value: Value = serde_json::from_str(include_str!("fixtures/result-v2.json")).unwrap();
    let mut wrong_job = value.clone();
    wrong_job["job_id"] = "87654321-4321-4321-8321-cba987654321".into();
    let mut unverified = value.clone();
    unverified["engine_result"]["matches"][0]["verified"] = false.into();
    let mut invalid_password = value;
    invalid_password["engine_result"]["matches"][0]["password_hex"] = "bad-hex".into();
    let path = format!("/v2/jobs/{ID}/result");
    let (url, worker) = server(vec![
        exchange("GET", &path, wrong_job),
        exchange("GET", &path, unverified),
        exchange("GET", &path, invalid_password),
    ]);
    let directory = tempfile::tempdir().unwrap();
    let export = directory.path().join("result.json");
    for _ in 0..3 {
        let reply = Command::new(client_executable())
            .args([
                "--server",
                &url,
                "result",
                ID,
                "--results-file",
                export.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert_eq!(reply.status.code(), Some(1));
        assert!(reply.stdout.is_empty());
        assert!(!export.exists());
    }
    worker.join().unwrap();
}

#[tokio::test]
async fn large_verified_results_cross_the_old_response_limit() {
    let mut value: Value = serde_json::from_str(include_str!("fixtures/result-v2.json")).unwrap();
    let mut found = value["engine_result"]["matches"][0].clone();
    found["password_hex"] = "00".repeat(63).into();
    found["password_display"] = "\\x00".repeat(63).into();
    found["ssid_hex"] = "00".repeat(32).into();
    found["ssid_display"] = "\\x00".repeat(32).into();
    let matches: Vec<Value> = (0..40_000)
        .map(|line| {
            let mut item = found.clone();
            item["line"] = (line + 1).into();
            item["record_id"] = format!("{line:064x}").into();
            item
        })
        .collect();
    value["engine_result"]["total_records"] = 40_000.into();
    value["engine_result"]["recovered"] = 40_000.into();
    value["engine_result"]["matches"] = matches.into();
    let bytes = serde_json::to_vec(&value).unwrap().len();
    assert!(bytes > 32 * 1024 * 1024);
    assert!(bytes < wifi_recovery_client::contract::RESULT_LIMIT);
    let path = format!("/v2/jobs/{ID}/result");
    let (url, worker) = server(vec![exchange("GET", &path, value)]);
    let api = wifi_recovery_client::api::Api::new(&url).unwrap();
    let result = api.get(&path).await.unwrap();
    wifi_recovery_client::output::validate_result(&result, ID.parse().unwrap()).unwrap();
    assert_eq!(
        result["engine_result"]["matches"].as_array().unwrap().len(),
        40_000
    );
    worker.join().unwrap();
}

#[test]
fn incremental_preview_submission_and_display_use_the_same_range() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("synthetic.hc22000");
    std::fs::write(&input, "synthetic capture").unwrap();
    let mut reply = job();
    reply["search"]["increment"] = true.into();
    reply["search"]["increment_min"] = 8.into();
    reply["search"]["increment_max"] = 10.into();
    reply["mask_ranges"] = json!([{"minimum":8,"maximum":10}]);
    let expected = vec![
        r#""increment":true"#,
        r#""increment_min":8"#,
        r#""increment_max":10"#,
        r#""value":"Home?d?d?d?d?d?d"#,
    ];
    let mut preview = exchange(
        "POST",
        "/v2/previews",
        json!({"schema":2,"valid_candidates":"1110000"}),
    );
    preview.body_contains = expected.clone();
    let mut submission = exchange("POST", "/v2/jobs", reply.clone());
    submission.body_contains = expected;
    let (url, worker) = server(vec![
        preview,
        submission,
        exchange("GET", &format!("/v2/jobs/{ID}"), reply),
    ]);
    let flags = [
        "--increment",
        "--increment-min",
        "8",
        "--increment-max",
        "10",
    ];
    let mut preview_args = vec!["preview", "--mode", "mask", "--mask", "Home?d?d?d?d?d?d"];
    preview_args.extend(flags);
    assert_eq!(
        successful(call(&url, &preview_args))["valid_candidates"],
        "1110000"
    );
    let mut submit_args = vec![
        "submit",
        input.to_str().unwrap(),
        "--mode",
        "mask",
        "--mask",
        "Home?d?d?d?d?d?d",
    ];
    submit_args.extend(flags);
    assert_eq!(
        successful(call(&url, &submit_args))["search"]["increment_max"],
        10
    );
    let output = Command::new(client_executable())
        .args(["--server", &url, "status", ID])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("8–10 bytes (incremental)")
    );
    worker.join().unwrap();
}

#[test]
fn watch_streams_snapshots_and_rejects_ambiguous_prefixes() {
    let mut running = job();
    running["state"] = "running".into();
    let (url, worker) = server(vec![
        exchange("GET", "/v2/system", system()),
        exchange("GET", &format!("/v2/jobs/{ID}"), running),
        exchange("GET", "/v2/system", system()),
        exchange("GET", &format!("/v2/jobs/{ID}"), job()),
        exchange(
            "GET",
            "/v2/jobs?limit=100&offset=0",
            json!({"total":"2","jobs":[job(),other_job("1234abcd-1234-4234-8234-123456789abc")]}),
        ),
    ]);
    let output = call(&url, &["--poll-interval", "0.1", "watch", ID]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().lines().count(), 2);
    let ambiguous = call(&url, &["status", "1234"]);
    assert_eq!(ambiguous.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&ambiguous.stderr).contains("matches 2 jobs"));
    worker.join().unwrap();
}

#[test]
fn job_commands_reject_missing_and_mismatched_identity() {
    let path = format!("/v2/jobs/{ID}");
    let wrong = other_job("abcdefab-1234-4234-8234-123456789abc");
    let (url, worker) = server(vec![
        exchange("GET", &path, wrong.clone()),
        exchange("POST", &format!("{path}/stop"), wrong.clone()),
        exchange("POST", &format!("{path}/resume"), wrong.clone()),
        exchange("GET", "/v2/system", system()),
        exchange("GET", &path, wrong),
        exchange("GET", &path, json!({"state":"recovered"})),
    ]);
    for command in ["status", "stop", "resume", "watch", "status"] {
        let reply = call(&url, &[command, ID]);
        assert_eq!(
            reply.status.code(),
            Some(1),
            "{command} accepted another job"
        );
        assert!(reply.stdout.is_empty(), "Invalid job must not be displayed");
    }
    worker.join().unwrap();
}

#[test]
fn submission_rejects_a_success_response_without_a_job() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("synthetic.hc22000");
    std::fs::write(&input, "public synthetic fixture").unwrap();
    let (url, worker) = server(vec![exchange("POST", "/v2/jobs", json!({"accepted":true}))]);
    let reply = call(
        &url,
        &[
            "submit",
            input.to_str().unwrap(),
            "--mode",
            "mask",
            "--mask",
            "password",
        ],
    );
    assert_eq!(reply.status.code(), Some(1));
    assert!(reply.stdout.is_empty());
    worker.join().unwrap();
}

#[test]
fn oversized_submission_is_rejected_before_network_io() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("oversized.hc22000");
    std::fs::File::create(&input)
        .unwrap()
        .set_len(256 * 1024 * 1024 + 1)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let reply = call(
        &url,
        &[
            "submit",
            input.to_str().unwrap(),
            "--mode",
            "mask",
            "--mask",
            "password",
        ],
    );
    assert_eq!(reply.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&reply.stderr).contains("256 MiB"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn malformed_resource_responses_fail_without_panicking() {
    let mut unsupported = system();
    unsupported["contract"] = 1.into();
    let (url, worker) = server(vec![
        exchange("GET", "/readyz", json!({"contract":2})),
        exchange("GET", "/v2/system", json!(42)),
        exchange("GET", "/v2/system", unsupported),
    ]);
    for args in [vec!["info"], vec!["info", "--watch"]] {
        let reply = call(&url, &args);
        assert_eq!(reply.status.code(), Some(1));
        assert!(!String::from_utf8_lossy(&reply.stderr).contains("panicked"));
    }
    worker.join().unwrap();
}

#[test]
fn closed_stdout_is_an_output_error_instead_of_a_panic() {
    let (url, worker) = server(vec![exchange("GET", &format!("/v2/jobs/{ID}"), job())]);
    let mut child = Command::new(client_executable())
        .args(["--server", &url, "--json", "status", ID])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let reply = child.wait_with_output().unwrap();
    worker.join().unwrap();
    assert_eq!(reply.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&reply.stderr).contains("panicked"));
}

#[test]
fn license_output_handles_closed_stdout() {
    let mut child = Command::new(client_executable())
        .arg("--licenses")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let reply = child.wait_with_output().unwrap();
    assert_eq!(reply.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&reply.stderr).contains("panicked"));
}

#[test]
fn human_status_escapes_terminal_control_characters() {
    let mut value = job();
    value["filename"] = "capture\u{1b}[31m.hc22000".into();
    let (url, worker) = server(vec![exchange("GET", &format!("/v2/jobs/{ID}"), value)]);
    let reply = Command::new(client_executable())
        .args(["--server", &url, "status", ID])
        .output()
        .unwrap();
    worker.join().unwrap();
    assert!(reply.status.success());
    assert!(!reply.stdout.contains(&27));
    let text = String::from_utf8(reply.stdout).unwrap();
    assert!(text.contains("Pattern") && !text.contains("kH/s (engine run average):"));
    assert!(text.contains("\\u{1b}[31m"));
}

#[test]
fn compact_and_detailed_status_are_read_only_and_json_keeps_the_complete_job() {
    let mut value = job();
    value["state"] = "running".into();
    value["search"]["time_limit_seconds"] = "0".into();
    value["progress"]["fresh"] = true.into();
    value["progress"]["fraction"] = 0.125.into();
    value["progress"]["candidate_text"] = "ABCDEF12".into();
    value["progress"]["candidate_hex"] = "4142434445463132".into();
    value["progress"]["candidates_per_second"] = 123456.0.into();
    let path = format!("/v2/jobs/{ID}");
    let (url, worker) = server(vec![
        exchange("GET", &path, value.clone()),
        exchange("GET", &path, value.clone()),
        exchange("GET", &path, value.clone()),
    ]);
    for details in [false, true] {
        let mut command = Command::new(client_executable());
        command.args(["--server", &url, "status", ID]);
        if details {
            command.arg("--details");
        }
        let reply = command.output().unwrap();
        assert!(
            reply.status.success(),
            "{}",
            String::from_utf8_lossy(&reply.stderr)
        );
        let text = String::from_utf8(reply.stdout).unwrap();
        assert!(text.contains("Latest batch candidate: ABCDEF12"));
        assert_eq!(text.contains("4142434445463132"), details);
        assert_eq!(text.contains("Created / first started (UTC)"), details);
        assert_eq!(text.contains("Resume available:"), details);
        if !details {
            assert!(text.contains("12.5% complete"));
            assert!(text.contains("123k candidates/s average"));
        }
    }
    assert_eq!(successful(call(&url, &["status", ID])), value);
    worker.join().unwrap();
}

#[test]
fn watch_uses_the_compact_job_view_and_details_include_resources() {
    let mut finished = job();
    finished["progress"]["candidate_text"] = "ABCDEF12".into();
    let path = format!("/v2/jobs/{ID}");
    let (url, worker) = server(vec![
        exchange("GET", "/v2/system", system()),
        exchange("GET", &path, finished.clone()),
        exchange("GET", "/v2/system", system()),
        exchange("GET", &path, finished),
    ]);
    for details in [false, true] {
        let mut command = Command::new(client_executable());
        command.args(["--server", &url, "watch", ID]);
        if details {
            command.arg("--details");
        }
        let reply = command.output().unwrap();
        assert!(reply.status.success());
        let text = String::from_utf8(reply.stdout).unwrap();
        assert!(text.contains("Latest batch candidate: ABCDEF12"));
        assert_eq!(text.contains("RAM used/available/total"), details);
    }
    worker.join().unwrap();
}

#[test]
#[cfg(unix)]
fn ctrl_c_ends_only_the_local_watch() {
    let mut running = job();
    running["state"] = "running".into();
    let (url, worker) = server(vec![
        exchange("GET", "/v2/system", system()),
        exchange("GET", &format!("/v2/jobs/{ID}"), running),
    ]);
    let mut child = Command::new(client_executable())
        .args([
            "--server",
            &url,
            "--poll-interval",
            "30",
            "--json",
            "watch",
            ID,
        ])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    worker.join().unwrap();
    assert!(
        Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(child.wait().unwrap().code(), Some(130));
}
