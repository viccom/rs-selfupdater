//! Minimal self-updater example.
//!
//! Checks the manifest at `https://example.com/latest.json`, and if a newer
//! release exists for the current OS/arch, downloads it, verifies its SHA256,
//! atomically replaces the current binary, and restarts.
//!
//! Run with:
//!     cargo run --example minimal -- https://example.com/latest.json
//!
//! Or, with signature verification enabled:
//!     cargo run --example minimal -- https://example.com/latest.json minisign.pub

use std::process::ExitCode;

use selfupdater::{HttpSource, Updater, UpdaterOptions};

fn main() -> ExitCode {
    tracing_subscriber::fmt::init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(url) = args.first() else {
        eprintln!("usage: minimal <manifest-url> [minisign.pub]");
        return ExitCode::from(2);
    };

    // Optional second arg: path to a minisign public key file.
    let public_key = match args.get(1) {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("failed to read pubkey {}: {}", path, e);
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };

    let source = match HttpSource::new(url) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to create source: {}", e);
            return ExitCode::FAILURE;
        }
    };

    let opts = UpdaterOptions {
        public_key,
        ..Default::default()
    };
    let updater = Updater::new(source, env!("CARGO_PKG_VERSION"), opts);

    match updater.check() {
        Ok(None) => {
            println!("already up to date ({})", updater.current_version());
            ExitCode::SUCCESS
        }
        Ok(Some(release)) => {
            println!(
                "upgrading {} -> {}",
                updater.current_version(),
                release.version
            );
            if let Err(e) = updater.update_and_restart(&release) {
                eprintln!("update failed: {}", e);
                return ExitCode::FAILURE;
            }
            // update_and_restart only returns on Unix if execv fails.
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("check failed: {}", e);
            ExitCode::FAILURE
        }
    }
}
