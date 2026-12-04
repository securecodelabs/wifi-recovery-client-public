use clap::Parser;
use serde_json::json;
use wifi_recovery_client::{
    args::{Action, Options},
    conversion,
};

#[test]
fn filters_use_explicit_normalized_bytes_and_preview_has_no_alias() {
    let options = Options::try_parse_from([
        "client",
        "preview",
        "--input",
        "capture.pcapng",
        "--mode",
        "mask",
        "--mask",
        "password",
        "--bssid",
        "02:AA:BB:CC:DD:EE",
        "--ssid",
        "ąžuolas",
    ])
    .unwrap();
    let Action::Preview(preview) = options.command else {
        panic!("expected preview")
    };
    assert_eq!(
        serde_json::to_value(preview.request.conversion.normalized().unwrap()).unwrap(),
        json!({"bssid":"02aabbccddee","ssid_hex":hex::encode("ąžuolas")})
    );
    assert!(
        Options::try_parse_from([
            "client", "preview", "--hashes", "file", "--mode", "mask", "--mask", "password"
        ])
        .is_err()
    );
    for flags in [
        vec!["--ssid", "abc"],
        vec![
            "--bssid",
            "021122334455",
            "--ssid",
            "abc",
            "--ssid-hex",
            "616263",
        ],
    ] {
        let mut args = vec!["client", "preview", "--mode", "mask", "--mask", "password"];
        args.extend(flags);
        assert!(Options::try_parse_from(args).is_err());
    }
}

#[test]
fn conversion_summary_uses_bounded_decimal_strings() {
    let mut value = json!({"conversion":{"format":"pcapng","converter_version":"0.4.0","pairing_window_ms":"5000","options":{},"exported_records":"1","warnings":{"skipped_packets":"0","skipped_m2":"0","duplicate_exports":"0"}}});
    conversion::validate(&value).unwrap();
    for bad in [json!(1), json!("0"), json!("100001"), json!("01")] {
        value["conversion"]["exported_records"] = bad;
        assert!(conversion::validate(&value).is_err());
    }
}
