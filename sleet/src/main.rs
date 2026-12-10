//! Sleet — an OMS LA-CAL WebSocket server.
//!
//! Loads configuration and an OMS XSD schema at startup, then listens for
//! WebSocket connections using the OWP subprotocol. Each connection performs
//! an INIT handshake and can then PUB/SUB/UNSUB OMS JSON messages with
//! structural validation against the loaded schema.

mod admin;
mod config;
mod router;
mod server;
mod telemetry;

#[allow(unused_imports)]
use sleet::{facets, schema, validator};

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Instant;

use futures_util::future::{Either, select};
use futures_util::pin_mut;
use metrics_exporter_prometheus::{BuildError, Matcher, PrometheusBuilder, PrometheusHandle};
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

/// Default path used when no explicit configuration path is passed.
const DEFAULT_CONFIG_PATH: &str = "config/server.toml";

/// CLI action resolved from command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CliAction {
    /// Run the server using the provided configuration path.
    Run { config_path: String },
    /// Execute a simple HTTP health check against the local admin listener.
    HealthCheck { port: u16 },
    /// Print usage and exit successfully.
    Help,
    /// Print version and exit successfully.
    Version,
}

/// Parse command-line arguments into a high-level action.
fn parse_cli_args<I, E>(args: I, env_var: E) -> Result<CliAction, String>
where
    I: IntoIterator<Item = String>,
    E: Fn(&str) -> Result<String, std::env::VarError>,
{
    let mut iter = args.into_iter();
    let _program = iter.next();

    let Some(first) = iter.next() else {
        return Ok(CliAction::Run {
            config_path: DEFAULT_CONFIG_PATH.to_owned(),
        });
    };

    if first == "--health-check" {
        if let Some(extra) = iter.next() {
            return Err(format!("unexpected argument: {extra}"));
        }
        match env_var("SLEET_METRICS_PORT") {
            Ok(port_str) => {
                let port: u16 = port_str
                    .parse()
                    .map_err(|_| format!("invalid port in SLEET_METRICS_PORT: {port_str}"))?;
                return Ok(CliAction::HealthCheck { port });
            }
            Err(_) => {
                return Err(
                    "SLEET_METRICS_PORT environment variable is required for health check"
                        .to_owned(),
                );
            }
        }
    }
    if first == "--help" || first == "-h" {
        return Ok(CliAction::Help);
    }
    if first == "--version" || first == "-V" {
        return Ok(CliAction::Version);
    }

    if first.starts_with('-') {
        return Err(format!("unknown option: {first}"));
    }

    if let Some(extra) = iter.next() {
        return Err(format!("unexpected argument: {extra}"));
    }

    Ok(CliAction::Run { config_path: first })
}

/// Print command usage information.
fn print_usage() {
    println!(
        "Usage: sleet [OPTIONS] [CONFIG_PATH]\n\
         \n\
         Arguments:\n\
           CONFIG_PATH     Path to server TOML config (default: {DEFAULT_CONFIG_PATH})\n\
         \n\
         Options:\n\
           --health-check         Run a fast local TCP health check (requires SLEET_METRICS_PORT)\n\
           -h, --help             Print help\n\
           -V, --version          Print version"
    );
}

/// Load and validate the server configuration.
fn load_config(config_path: &str) -> Arc<config::Config> {
    match config::load(std::path::Path::new(config_path)) {
        Ok(cfg) => {
            // Delay tracing until telemetry is initialized, but we want to log the
            // resolved UUIDs. We'll do it later in main().
            Arc::new(cfg)
        }
        Err(e) => {
            error!("configuration error: {e}");
            std::process::exit(1);
        }
    }
}

/// Install the final tracing subscriber using loaded configuration.
fn init_configured_tracing(config: &config::Config) {
    let log_format = if config.server.log_format == "json" {
        telemetry::LogFormat::Json
    } else {
        telemetry::LogFormat::Text
    };

    if let Err(e) = telemetry::init_tracing(
        log_format,
        config.server.log_level.as_deref(),
        config.server.otlp_endpoint.as_deref(),
    ) {
        error!("tracing initialization error: {e}");
        std::process::exit(1);
    }
}

/// Load and parse the configured UCI schema.
fn load_schema(config: &config::Config) -> Arc<schema::model::Schema> {
    match schema::parser::parse(&config.server.schema_path) {
        Ok(schema) => {
            if let Err(message) = validate_schema_version(&config.server.schema_version, &schema) {
                error!("schema configuration error: {message}");
                std::process::exit(1);
            }

            info!(
                schema_version = schema.version.as_deref().unwrap_or(""),
                elements = schema.global_elements.len(),
                types = schema.complex_types.len(),
                facets = schema.facet_count(),
                "schema loaded"
            );
            Arc::new(schema)
        }
        Err(e) => {
            error!("schema parse error: {e}");
            std::process::exit(1);
        }
    }
}

/// Verify the configured schema version matches the loaded XSD declaration.
fn validate_schema_version(
    configured_schema_version: &str,
    schema: &schema::model::Schema,
) -> Result<(), String> {
    let loaded_schema_version = schema
        .version
        .as_deref()
        .ok_or_else(|| "loaded schema does not declare a version attribute".to_owned())?;

    if loaded_schema_version == configured_schema_version {
        Ok(())
    } else {
        Err(format!(
            "configured schema_version '{configured_schema_version}' does not match loaded schema version '{loaded_schema_version}'"
        ))
    }
}

/// Collect process metrics and run Prometheus recorder upkeep for one telemetry tick.
fn run_telemetry_tick(
    process_collector: &metrics_process::Collector,
    upkeep_handle: &PrometheusHandle,
) {
    process_collector.collect();
    upkeep_handle.run_upkeep();
}

const DURATION_BUCKETS: &[f64] = &[
    0.000_05, 0.000_1, 0.000_25, 0.000_5, 0.001, 0.002_5, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5,
    1.0,
];
const MESSAGE_SIZE_BUCKETS: &[f64] = &[
    64.0,
    256.0,
    1_024.0,
    4_096.0,
    16_384.0,
    65_536.0,
    262_144.0,
    1_048_576.0,
];
const CLIENT_QUEUE_DEPTH_BUCKETS: &[f64] = &[
    0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0, 1_024.0,
];

/// Build the Prometheus recorder builder with explicit histogram buckets.
fn build_prometheus_builder() -> Result<PrometheusBuilder, BuildError> {
    PrometheusBuilder::new()
        .set_buckets_for_metric(
            Matcher::Full("sleet_message_processing_duration_seconds".to_owned()),
            DURATION_BUCKETS,
        )?
        .set_buckets_for_metric(
            Matcher::Full("sleet_validation_duration_seconds".to_owned()),
            DURATION_BUCKETS,
        )?
        .set_buckets_for_metric(
            Matcher::Full("sleet_message_size_bytes".to_owned()),
            MESSAGE_SIZE_BUCKETS,
        )?
        .set_buckets_for_metric(
            Matcher::Full("sleet_client_queue_depth".to_owned()),
            CLIENT_QUEUE_DEPTH_BUCKETS,
        )
}

/// Install the Prometheus recorder when the admin listener is configured.
fn install_metrics(config: &config::Config) -> Result<Option<PrometheusHandle>, String> {
    if config.server.metrics_bind_addr.is_none() {
        return Ok(None);
    }

    let handle = build_prometheus_builder()
        .and_then(PrometheusBuilder::install_recorder)
        .map_err(|e| format!("metrics recorder initialization error: {e}"))?;
    telemetry::describe_metrics();

    let upkeep_handle = handle.clone();
    let process_collector = metrics_process::Collector::default();
    process_collector.describe();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
        loop {
            interval.tick().await;
            run_telemetry_tick(&process_collector, &upkeep_handle);
        }
    });

    Ok(Some(handle))
}

/// Build the shared admin endpoint state.
fn make_admin_state(
    config: &config::Config,
    active_connections: Arc<AtomicU64>,
    ready: Arc<AtomicBool>,
) -> Arc<admin::AdminState> {
    Arc::new(admin::AdminState {
        start_time: Instant::now(),
        schema_version: config.server.schema_version.clone(),
        active_connections,
        ready,
    })
}

/// Start the admin listener when both its bind address and metrics handle exist.
fn spawn_admin_listener(
    config: &config::Config,
    admin_state: Arc<admin::AdminState>,
    metrics_handle: Option<PrometheusHandle>,
    shutdown: &CancellationToken,
) -> Option<tokio::task::JoinHandle<Result<(), admin::AdminError>>> {
    let bind_addr = config.server.metrics_bind_addr?;
    let handle = metrics_handle?;
    let admin_shutdown = shutdown.clone();

    Some(tokio::spawn(admin::run(
        bind_addr,
        admin_state,
        handle,
        admin_shutdown,
    )))
}

fn flatten_server_result(
    result: Result<Result<(), server::ServerError>, tokio::task::JoinError>,
) -> Result<(), String> {
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("server error: {e}")),
        Err(e) => Err(format!("server task failed: {e}")),
    }
}

fn flatten_admin_result(
    result: Result<Result<(), admin::AdminError>, tokio::task::JoinError>,
) -> Result<(), String> {
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("admin listener error: {e}")),
        Err(e) => Err(format!("admin listener task failed: {e}")),
    }
}

/// Execute a fast, standalone HTTP GET against the local `/health` endpoint.
///
/// This avoids spinning up the Tokio runtime or initializing complex
/// dependencies just to check container health. Returns `Ok` if a 200 is
/// received, otherwise returns an error description. The response reader
/// is clamped to at most 1024 bytes using `std::io::Read::take` to prevent
/// unbounded memory growth on oversized or streaming responses.
fn run_health_check(port: u16) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}"))
        .map_err(|e| format!("connection failed: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| format!("failed to set read timeout: {e}"))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| format!("failed to set write timeout: {e}"))?;

    stream
        .write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .map_err(|e| format!("write failed: {e}"))?;

    let mut response = String::new();
    stream
        .take(1024)
        .read_to_string(&mut response)
        .map_err(|e| format!("read failed: {e}"))?;

    if response.starts_with("HTTP/1.0 200") || response.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err(format!(
            "unhealthy response: {}",
            response.lines().next().unwrap_or("")
        ))
    }
}

async fn run_until_shutdown(
    config: Arc<config::Config>,
    schema: Arc<schema::model::Schema>,
    router: Arc<router::Router>,
    shutdown: CancellationToken,
    active_connections: Arc<AtomicU64>,
    ready: Arc<AtomicBool>,
    admin_task: Option<tokio::task::JoinHandle<Result<(), admin::AdminError>>>,
) -> Result<(), String> {
    let mut server_task = tokio::spawn(server::run(
        config,
        schema,
        router,
        shutdown.clone(),
        active_connections,
        ready,
    ));

    let Some(mut admin_task) = admin_task else {
        return flatten_server_result(server_task.await);
    };

    tokio::select! {
        server_result = &mut server_task => {
            let server_outcome = flatten_server_result(server_result);
            shutdown.cancel();
            let admin_outcome = flatten_admin_result(admin_task.await);
            server_outcome.and(admin_outcome)
        }
        admin_result = &mut admin_task => {
            let admin_outcome = flatten_admin_result(admin_result);
            if admin_outcome.is_err() || !shutdown.is_cancelled() {
                shutdown.cancel();
                return match admin_outcome {
                    Ok(()) => Err("admin listener exited unexpectedly".to_owned()),
                    Err(message) => Err(message),
                };
            }

            flatten_server_result(server_task.await)
        }
    }
}

/// Wait for process shutdown signals and cancel the shared token.
async fn shutdown_signal(token: CancellationToken) {
    #[cfg(unix)]
    {
        let mut sigterm =
            match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                Ok(stream) => stream,
                Err(e) => {
                    error!("failed to register SIGTERM handler: {e}");
                    token.cancel();
                    return;
                }
            };

        let sigint = tokio::signal::ctrl_c();
        let sigterm_recv = sigterm.recv();
        pin_mut!(sigint, sigterm_recv);

        match select(sigint, sigterm_recv).await {
            Either::Left((_ok, _remaining)) => {
                info!("received SIGINT");
                token.cancel();
            }
            Either::Right((_term, _remaining)) => {
                info!("received SIGTERM");
                token.cancel();
            }
        }
    }

    #[cfg(not(unix))]
    {
        if let Err(e) = tokio::signal::ctrl_c().await {
            error!("failed to register SIGINT handler: {e}");
        } else {
            info!("received SIGINT");
        }
        token.cancel();
    }
}

fn main() {
    let cli_action = match parse_cli_args(std::env::args(), |k| std::env::var(k)) {
        Ok(action) => action,
        Err(message) => {
            eprintln!("{message}");
            print_usage();
            std::process::exit(1);
        }
    };

    let CliAction::Run { config_path } = cli_action else {
        match cli_action {
            CliAction::HealthCheck { port } => match run_health_check(port) {
                Ok(()) => return, // exit 0
                Err(message) => {
                    eprintln!("health check failed: {message}");
                    std::process::exit(1);
                }
            },
            CliAction::Help => print_usage(),
            CliAction::Version => println!("{}", env!("CARGO_PKG_VERSION")),
            CliAction::Run { .. } => unreachable!("run action handled above"),
        }
        return;
    };

    run_server(&config_path);
}

/// Only the long-lived server needs an asynchronous runtime.
#[tokio::main]
async fn run_server(config_path: &str) {
    let bootstrap_guard = telemetry::init_bootstrap();
    let config = load_config(config_path);
    init_configured_tracing(&config);
    drop(bootstrap_guard);

    info!(
        system_uuid = %config.server.system_uuid,
        subsystem_uuid = %config.server.subsystem_uuid,
        "resolved OMS identity UUIDs"
    );

    let schema = load_schema(&config);
    let active_connections = Arc::new(AtomicU64::new(0));
    let ready = Arc::new(AtomicBool::new(false));
    let admin_state =
        make_admin_state(&config, Arc::clone(&active_connections), Arc::clone(&ready));
    let metrics_handle = match install_metrics(&config) {
        Ok(handle) => handle,
        Err(message) => {
            error!("{message}");
            std::process::exit(1);
        }
    };
    let router = Arc::new(router::Router::new());
    let shutdown = CancellationToken::new();

    tokio::spawn(shutdown_signal(shutdown.clone()));
    let admin_task = spawn_admin_listener(&config, admin_state, metrics_handle, &shutdown);

    if let Err(message) = run_until_shutdown(
        config,
        schema,
        router,
        shutdown,
        active_connections,
        ready,
        admin_task,
    )
    .await
    {
        error!("{message}");
        std::process::exit(1);
    }

    info!("shutdown complete");
}

#[cfg(test)]
mod tests {
    use super::{CliAction, parse_cli_args, validate_schema_version};
    use crate::schema::model::Schema;

    #[test]
    fn parse_help_flag() {
        let action = parse_cli_args(["sleet".to_owned(), "--help".to_owned()], |k| {
            std::env::var(k)
        })
        .expect("help flag should parse");
        assert_eq!(action, CliAction::Help);
    }

    #[test]
    fn parse_version_flag() {
        let action = parse_cli_args(["sleet".to_owned(), "--version".to_owned()], |k| {
            std::env::var(k)
        })
        .expect("version flag should parse");
        assert_eq!(action, CliAction::Version);
    }

    #[test]
    fn parse_default_config_path() {
        let action = parse_cli_args(["sleet".to_owned()], |k| std::env::var(k))
            .expect("empty args should parse");
        assert_eq!(
            action,
            CliAction::Run {
                config_path: "config/server.toml".to_owned(),
            }
        );
    }

    #[test]
    fn parse_custom_config_path() {
        let action = parse_cli_args(["sleet".to_owned(), "./custom.toml".to_owned()], |k| {
            std::env::var(k)
        })
        .expect("custom path should parse");
        assert_eq!(
            action,
            CliAction::Run {
                config_path: "./custom.toml".to_owned(),
            }
        );
    }

    #[test]
    fn parse_health_check_with_env() {
        let action = parse_cli_args(["sleet".to_owned(), "--health-check".to_owned()], |key| {
            if key == "SLEET_METRICS_PORT" {
                Ok("21312".to_owned())
            } else {
                Err(std::env::VarError::NotPresent)
            }
        })
        .expect("--health-check should parse with env var");
        assert_eq!(action, CliAction::HealthCheck { port: 21312 });
    }

    #[test]
    fn parse_health_check_missing_env() {
        let error = parse_cli_args(["sleet".to_owned(), "--health-check".to_owned()], |_| {
            Err(std::env::VarError::NotPresent)
        })
        .expect_err("--health-check without env var should fail");
        assert!(error.contains("SLEET_METRICS_PORT environment variable is required"));
    }

    #[test]
    fn parse_health_check_invalid_env() {
        let error = parse_cli_args(["sleet".to_owned(), "--health-check".to_owned()], |key| {
            if key == "SLEET_METRICS_PORT" {
                Ok("foo".to_owned())
            } else {
                Err(std::env::VarError::NotPresent)
            }
        })
        .expect_err("--health-check with invalid env var should fail");
        assert!(error.contains("invalid port in SLEET_METRICS_PORT: foo"));
    }

    #[test]
    fn parse_health_check_unexpected_argument() {
        let error = parse_cli_args(
            [
                "sleet".to_owned(),
                "--health-check".to_owned(),
                "config/server.toml".to_owned(),
            ],
            |key| {
                if key == "SLEET_METRICS_PORT" {
                    Ok("21312".to_owned())
                } else {
                    Err(std::env::VarError::NotPresent)
                }
            },
        )
        .expect_err("--health-check with argument should fail");
        assert!(error.contains("unexpected argument: config/server.toml"));
    }

    #[test]
    fn parse_unknown_option_fails() {
        let error = parse_cli_args(["sleet".to_owned(), "--bogus".to_owned()], |k| {
            std::env::var(k)
        })
        .expect_err("unknown options should fail");
        assert!(error.contains("unknown option"));
    }

    #[test]
    fn schema_version_validation_accepts_matching_loaded_version() {
        let mut schema = Schema::new();
        schema.version = Some("002.5.0".to_owned());

        validate_schema_version("002.5.0", &schema)
            .expect("matching schema version should be accepted");
    }

    #[test]
    fn schema_version_validation_rejects_mismatch() {
        let mut schema = Schema::new();
        schema.version = Some("003.0.0".to_owned());

        let error = validate_schema_version("002.5.0", &schema)
            .expect_err("mismatched schema version should be rejected");

        assert!(error.contains("configured schema_version '002.5.0'"));
        assert!(error.contains("loaded schema version '003.0.0'"));
    }

    #[test]
    fn schema_version_validation_rejects_missing_loaded_version() {
        let schema = Schema::new();

        let error = validate_schema_version("002.5.0", &schema)
            .expect_err("missing schema version should be rejected");

        assert!(error.contains("does not declare a version attribute"));
    }

    #[test]
    fn run_health_check_connection_refused() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener); // Ensure the port is closed

        let err = super::run_health_check(port).expect_err("connection should fail");
        assert!(err.contains("connection failed"));
    }

    #[test]
    fn run_health_check_read_timeout() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            if let Ok((_stream, _)) = listener.accept() {
                // Keep the stream alive but don't send any data to cause a read timeout
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
        });

        let err = super::run_health_check(port).expect_err("read should timeout");
        assert!(err.contains("read failed"));
    }

    #[test]
    fn run_health_check_success() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut req = [0u8; 256];
                let _ = stream.read(&mut req);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK");
            }
        });

        super::run_health_check(port).expect("healthy 200 response should succeed");
    }

    #[test]
    fn run_health_check_oversized_success() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut req = [0u8; 256];
                let _ = stream.read(&mut req);
                let mut data = Vec::with_capacity(3000);
                data.extend_from_slice(b"HTTP/1.1 200 OK\r\nHeader: ");
                data.resize(3000, b'x');
                let _ = stream.write_all(&data);
            }
        });

        super::run_health_check(port).expect("oversized 200 response should succeed");
    }

    #[test]
    fn run_health_check_unhealthy_status() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut req = [0u8; 256];
                let _ = stream.read(&mut req);
                let _ = stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
            }
        });

        let err = super::run_health_check(port).expect_err("503 response should fail");
        assert!(err.contains("HTTP/1.1 503 Service Unavailable"));
    }

    #[test]
    fn run_health_check_oversized_unhealthy() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut req = [0u8; 256];
                let _ = stream.read(&mut req);
                let mut data = Vec::with_capacity(3000);
                data.extend_from_slice(b"HTTP/1.1 500 Internal Server Error ");
                data.resize(3000, b'x');
                let _ = stream.write_all(&data);
            }
        });

        let err = super::run_health_check(port).expect_err("500 response should fail");
        assert!(err.contains("HTTP/1.1 500 Internal Server Error"));
        assert!(
            err.len() <= 20 + 1024,
            "error message must be clamped to the 1024-byte limit"
        );
    }

    #[test]
    fn prometheus_recorder_upkeep_drains_histogram_samples_into_distribution() {
        let recorder = super::PrometheusBuilder::new()
            .set_bucket_duration(std::time::Duration::from_millis(10))
            .expect("bucket duration should be non-zero")
            .set_bucket_count(std::num::NonZeroU32::new(1_000).expect("non-zero bucket count"))
            .set_quantiles(&[1.0])
            .expect("quantiles should be non-empty")
            .build_recorder();
        let handle = recorder.handle();
        let process_collector = metrics_process::Collector::default();

        metrics::with_local_recorder(&recorder, || {
            for _ in 0..64 {
                metrics::histogram!("sleet_message_size_bytes").record(100.0);
            }
            super::run_telemetry_tick(&process_collector, &handle);
        });

        std::thread::sleep(std::time::Duration::from_millis(20));

        metrics::with_local_recorder(&recorder, || {
            metrics::histogram!("sleet_message_size_bytes").record(10.0);
        });

        let rendered = handle.render();
        assert!(
            rendered.contains("sleet_message_size_bytes{quantile=\"1\"} 100"),
            "upkeep tick must drain the first 64-sample block before newer bucket samples arrive: {rendered}"
        );
        assert!(rendered.contains("sleet_message_size_bytes_count 65"));
        assert!(rendered.contains("sleet_message_size_bytes_sum 6410"));
    }

    #[test]
    fn prometheus_builder_exports_histogram_buckets_for_all_metrics() {
        let recorder = super::build_prometheus_builder()
            .expect("prometheus builder should configure histogram buckets")
            .build_recorder();
        let handle = recorder.handle();

        metrics::with_local_recorder(&recorder, || {
            metrics::histogram!("sleet_message_processing_duration_seconds").record(0.002);
            metrics::histogram!("sleet_validation_duration_seconds").record(0.000_5);
            metrics::histogram!("sleet_message_size_bytes").record(512.0);
            metrics::histogram!("sleet_client_queue_depth").record(4.0);
        });
        handle.run_upkeep();

        let rendered = handle.render();
        for metric in [
            "sleet_message_processing_duration_seconds",
            "sleet_validation_duration_seconds",
            "sleet_message_size_bytes",
            "sleet_client_queue_depth",
        ] {
            assert!(
                rendered.contains(&format!("{metric}_bucket{{le=")),
                "missing histogram buckets for {metric}: {rendered}"
            );
            assert!(
                rendered.contains(&format!("{metric}_bucket{{le=\"+Inf\"}} 1")),
                "missing +Inf bucket for {metric}: {rendered}"
            );
            assert!(
                rendered.contains(&format!("{metric}_sum ")),
                "missing histogram sum for {metric}: {rendered}"
            );
            assert!(
                rendered.contains(&format!("{metric}_count 1")),
                "missing histogram count for {metric}: {rendered}"
            );
        }
    }
}
