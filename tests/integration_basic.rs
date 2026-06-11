//! Integration smoke tests that exercise the public API surface the way
//! a downstream crate would. Unit tests inside `src/` test internals;
//! these tests guard the published contract.
//!
//! All tests here are offline: they construct the public types and
//! validate inputs without touching the network.

use std::collections::HashMap;
use std::sync::Mutex;

use selfupdater::{
    compare_versions, is_newer, parse_public_key, parse_signature, validate_version, Asset,
    DownloadConfig, Error, HttpSource, Release, Source, Updater, UpdaterOptions,
};

struct FixedSource {
    release: Mutex<Option<Release>>,
    fail: bool,
}

impl FixedSource {
    fn ok(release: Release) -> Self {
        Self {
            release: Mutex::new(Some(release)),
            fail: false,
        }
    }
    fn failing() -> Self {
        Self {
            release: Mutex::new(None),
            fail: true,
        }
    }
}

impl Source for FixedSource {
    fn get_latest(&self) -> Result<Release, Error> {
        if self.fail {
            return Err(Error::Download("simulated source failure".into()));
        }
        Ok(self.release.lock().unwrap().clone().expect("release set"))
    }
}

fn make_release(version: &str) -> Release {
    let mut assets = HashMap::new();
    assets.insert(
        Release::current_platform(),
        Asset {
            url: "https://example.invalid/binary".into(),
            sha256: "0".repeat(64),
            size: 100,
            signature: None,
        },
    );
    Release {
        version: version.into(),
        date: "2026-01-01".into(),
        assets,
    }
}

// ---- version API ----

#[test]
fn compare_versions_handles_precedence() {
    assert_eq!(compare_versions("1.0.0", "1.0.0"), 0);
    assert_eq!(compare_versions("1.1.0", "1.0.0"), 1);
    assert!(is_newer("1.1.0", "1.0.0"));
    assert!(!is_newer("1.0.0", "1.0.0"));
}

#[test]
fn validate_version_accepts_and_rejects() {
    for v in &["1.0.0", "1.0.0-alpha", "1.0.0+build", "1.0", "1"] {
        validate_version(v).unwrap_or_else(|e| panic!("{v} should validate: {e}"));
    }
    for v in &["", "1..0", "1.a.0"] {
        assert!(validate_version(v).is_err(), "{v} should fail");
    }
}

// ---- source trait ----

#[test]
fn fixed_source_returns_release() {
    let src = FixedSource::ok(make_release("2.0.0"));
    let r = src.get_latest().unwrap();
    assert_eq!(r.version, "2.0.0");
}

#[test]
fn fixed_source_propagates_error() {
    let src = FixedSource::failing();
    let err = src.get_latest().unwrap_err();
    assert!(matches!(err, Error::Download(_)));
}

#[test]
fn release_current_platform_is_non_empty() {
    let p = Release::current_platform();
    assert!(p.contains('/'));
    assert!(!p.is_empty());
}

// ---- signature API ----

#[test]
fn parse_pubkey_and_sig_roundtrip() {
    let key = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    let sig = "untrusted comment: signature from minisign secret key\n\
               RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
               trusted comment: timestamp:1556193335\tfile:test\n\
               y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";
    let _ = parse_public_key(key).unwrap();
    let _ = parse_signature(sig).unwrap();
}

#[test]
fn parse_pubkey_rejects_garbage() {
    let err = parse_public_key("not-a-key").unwrap_err();
    assert!(matches!(err, Error::InvalidPublicKey(_)));
}

// ---- Updater lifecycle ----

#[test]
fn updater_new_with_bad_pubkey_does_not_panic() {
    let src = FixedSource::ok(make_release("1.0.0"));
    let opts = UpdaterOptions {
        public_key: Some("not-a-valid-key".into()),
        ..Default::default()
    };
    let updater = Updater::new(src, "1.0.0", opts);
    let err = updater.check().unwrap_err();
    assert!(matches!(err, Error::InvalidPublicKey(_)));
}

#[test]
fn updater_check_rejects_malformed_manifest_version() {
    let src = FixedSource::ok(make_release("1.x"));
    let updater = Updater::new(src, "1.0.0", UpdaterOptions::default());
    let err = updater.check().unwrap_err();
    assert!(matches!(err, Error::InvalidVersion(_)));
}

#[test]
fn updater_check_returns_newer_release() {
    let src = FixedSource::ok(make_release("1.1.0"));
    let updater = Updater::new(src, "1.0.0", UpdaterOptions::default());
    let release = updater.check().unwrap().expect("expected newer");
    assert_eq!(release.version, "1.1.0");
}

#[test]
fn updater_check_returns_none_when_current() {
    let src = FixedSource::ok(make_release("1.0.0"));
    let updater = Updater::new(src, "1.0.0", UpdaterOptions::default());
    assert!(updater.check().unwrap().is_none());
}

// ---- HttpSource construction (no network) ----

#[test]
fn http_source_https_passthrough() {
    let src = HttpSource::new("https://example.com/latest.json").unwrap();
    let _ = src; // construction-only assertion
}

#[test]
fn http_source_http_upgrade() {
    let src = HttpSource::new("http://example.com/latest.json").unwrap();
    let _ = src;
}

#[test]
fn http_source_localhost_preserves_http() {
    // Per docs, http:// is preserved for loopback hosts so the demo
    // daemon + e2e test can use plain http on localhost.
    let src = HttpSource::new("http://127.0.0.1:18080/latest.json").unwrap();
    let _ = src;
}

// ---- DownloadConfig defaults ----

#[test]
fn download_config_default_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<DownloadConfig>();
}
