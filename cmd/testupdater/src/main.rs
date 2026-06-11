use std::sync::Arc;

use clap::{Parser, Subcommand};

fn version() -> &'static str {
    option_env!("SELFUPDATER_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Parser)]
#[command(name = "testupdater", about = "selfupdater library test program")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start background daemon with REST API + web UI
    Daemon {
        /// URL to fetch release manifest (latest.json)
        update_url: String,
        /// Listen address (default: localhost:18080)
        #[arg(default_value = "localhost:18080")]
        addr: String,
    },
    /// Show daemon status and version
    Status {
        #[arg(default_value = "localhost:18080")]
        addr: String,
    },
    /// Check for updates
    Check {
        #[arg(default_value = "localhost:18080")]
        addr: String,
    },
    /// Trigger update + restart
    Update {
        #[arg(default_value = "localhost:18080")]
        addr: String,
    },
    /// Stop the daemon
    Stop {
        #[arg(default_value = "localhost:18080")]
        addr: String,
    },
    /// Show local version
    Version,
    /// Start mock update file server (serves own binary as v2.0.0)
    Serve {
        #[arg(default_value = ":9090")]
        addr: String,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match cli.command {
        Commands::Daemon { update_url, addr } => run_daemon(&update_url, &addr).await,
        Commands::Status { addr } => cli_get(&addr, "/api/version"),
        Commands::Check { addr } => cli_get(&addr, "/api/check"),
        Commands::Update { addr } => cli_post(&addr, "/api/update"),
        Commands::Stop { addr } => cli_post(&addr, "/api/stop"),
        Commands::Version => {
            println!(
                "testupdater {} ({}/{})",
                version(),
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            if let Ok(exe) = std::env::current_exe() {
                println!("exe: {}", exe.display());
            }
        }
        Commands::Serve { addr } => run_serve(&addr).await,
    }
}

// ===== Daemon =====

async fn run_daemon(update_url: &str, addr: &str) {
    let source = match selfupdater::HttpSource::new(update_url) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("failed to create HTTP source: {}", e);
            std::process::exit(1);
        }
    };
    let updater = Arc::new(selfupdater::Updater::new(
        source,
        version(),
        selfupdater::UpdaterOptions::default(),
    ));

    let app = selfupdater::server::router(updater.clone(), None)
        .route("/api/stop", axum::routing::post(handle_stop));

    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("failed to bind {}: {}", addr, e);
            std::process::exit(1);
        }
    };

    eprintln!("testupdater {} daemon started", version());
    eprintln!("  listen:  http://{}/", addr);
    eprintln!("  update:  {}", update_url);
    eprintln!("  pid:     {}", std::process::id());

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("server error: {}", e);
    }
}

async fn handle_stop() -> axum::Json<serde_json::Value> {
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        std::process::exit(0);
    });
    axum::Json(serde_json::json!({"status": "stopping"}))
}

// ===== CLI client =====

fn cli_get(addr: &str, path: &str) {
    cli_request("GET", addr, path);
}

fn cli_post(addr: &str, path: &str) {
    cli_request("POST", addr, path);
}

fn cli_request(method: &str, addr: &str, path: &str) {
    let url = format!("http://{}{}", addr, path);
    let client = reqwest::blocking::Client::new();
    let resp = match method {
        "POST" => client.post(&url).send(),
        _ => client.get(&url).send(),
    };
    match resp {
        Ok(r) => {
            match r.text() {
                Ok(body) => {
                    // Pretty-print JSON if possible
                    match serde_json::from_str::<serde_json::Value>(&body) {
                        Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or(body)),
                        Err(_) => println!("{}", body),
                    }
                }
                Err(e) => eprintln!("error reading response: {}", e),
            }
        }
        Err(e) => {
            eprintln!("daemon not reachable at {}: {}", addr, e);
            std::process::exit(1);
        }
    }
}

// ===== Mock update file server =====

async fn run_serve(addr: &str) {
    use sha2::Digest;

    let exe_path = std::env::current_exe().expect("failed to get exe path");

    // Compute SHA256 of our own binary
    let mut file = std::fs::File::open(&exe_path).expect("failed to open exe");
    let mut hasher = sha2::Sha256::new();
    std::io::copy(&mut file, &mut hasher).expect("failed to hash exe");
    let file_hash = format!("{:x}", hasher.finalize());

    let file_size = std::fs::metadata(&exe_path).map(|m| m.len()).unwrap_or(0);

    // Determine the listen address
    let listen_addr = if addr.starts_with(':') {
        format!("0.0.0.0{}", addr)
    } else {
        addr.to_string()
    };

    // Create serve directory with latest.json and the binary
    let serve_dir = std::env::temp_dir().join("selfupdate-serve");
    let download_dir = serve_dir.join("download");
    std::fs::create_dir_all(&download_dir).ok();

    // Use platform-correct binary name (e.g. "testupdater" on Linux, "testupdater.exe" on Windows)
    let bin_name = format!("testupdater{}", std::env::consts::EXE_SUFFIX);

    // Copy our binary to serve directory
    let serve_bin = download_dir.join(&bin_name);
    std::fs::copy(&exe_path, &serve_bin).ok();

    let host = if addr.starts_with(':') {
        format!("localhost{}", addr)
    } else {
        addr.to_string()
    };

    // Create latest.json
    let platform = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
    let latest = serde_json::json!({
        "version": "2.0.0",
        "date": chrono_now(),
        "assets": {
            platform: {
                "url": format!("http://{}/download/{}", host, bin_name),
                "sha256": file_hash,
                "size": file_size,
            }
        }
    });
    std::fs::write(
        serve_dir.join("latest.json"),
        serde_json::to_string_pretty(&latest).unwrap(),
    )
    .ok();

    eprintln!("mock update server on {}", listen_addr);
    eprintln!("  release:  http://{}/latest.json", host);
    eprintln!("  files:    {}/", serve_dir.display());
    eprintln!("  sha256:   {}...", &file_hash[..16.min(file_hash.len())]);

    let serve_dir = serve_dir.clone();
    let app = axum::Router::new()
        .route(
            "/latest.json",
            axum::routing::get({
                let serve_dir = serve_dir.clone();
                move || async move {
                    let path = serve_dir.join("latest.json");
                    match std::fs::read_to_string(path) {
                        Ok(body) => (
                            axum::http::StatusCode::OK,
                            [("content-type", "application/json")],
                            body,
                        ),
                        Err(_) => (
                            axum::http::StatusCode::NOT_FOUND,
                            [("content-type", "text/plain")],
                            "not found".to_string(),
                        ),
                    }
                }
            }),
        )
        .route(
            &format!("/download/{}", bin_name),
            axum::routing::get({
                let serve_dir = serve_dir.clone();
                let bin_name = bin_name.clone();
                move || async move {
                    let path = serve_dir.join("download").join(&bin_name);
                    match std::fs::read(path) {
                        Ok(body) => (
                            axum::http::StatusCode::OK,
                            [("content-type", "application/octet-stream")],
                            body,
                        ),
                        Err(_) => (
                            axum::http::StatusCode::NOT_FOUND,
                            [("content-type", "text/plain")],
                            Vec::new(),
                        ),
                    }
                }
            }),
        );

    let listener = tokio::net::TcpListener::bind(&listen_addr).await.unwrap();
    eprintln!("listening on http://{}", listen_addr);
    axum::serve(listener, app).await.unwrap();
}

fn chrono_now() -> String {
    // Simple UTC timestamp without chrono dependency.
    // If the system clock is set before 1970 (misconfigured RTC, no NTP),
    // fall back to 0 secs which yields "1970-01-01T00:00:00Z" instead of panicking.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Manual formatting: days since epoch -> Y-M-D H:M:S
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let h = time_of_day / 3600;
    let m = (time_of_day % 3600) / 60;
    let s = time_of_day % 60;

    // Days since 1970-01-01 to Y-M-D (simplified, good enough for test)
    let mut y = 1970i64;
    let mut remaining_days = days as i64;
    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining_days < days_in_year {
            break;
        }
        remaining_days -= days_in_year;
        y += 1;
    }
    let leap = is_leap(y);
    let month_days: [i64; 12] = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut mo = 0;
    for (i, &d) in month_days.iter().enumerate() {
        if remaining_days < d {
            mo = i + 1;
            break;
        }
        remaining_days -= d;
    }
    let d = remaining_days + 1;
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, mo, d, h, m, s)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}
