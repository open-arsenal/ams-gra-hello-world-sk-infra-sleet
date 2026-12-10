//! Verify synchronous CLI actions do not construct a Tokio runtime.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

#[test]
fn health_check_succeeds_without_tokio_runtime() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("ephemeral listener should bind");
    let port = listener
        .local_addr()
        .expect("listener should have local address")
        .port();

    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("health check should connect");
        let mut request = [0u8; 256];
        let bytes_read = stream
            .read(&mut request)
            .expect("health check request should be readable");
        let request_text = String::from_utf8_lossy(&request[..bytes_read]);
        assert!(
            request_text.starts_with("GET /health HTTP/1.0\r\n"),
            "unexpected health check request: {request_text:?}"
        );
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK")
            .expect("response write should succeed");
    });

    // Zero worker threads causes Tokio runtime initialization to panic (exit 101).
    let output = Command::new(env!("CARGO_BIN_EXE_sleet"))
        .env("TOKIO_WORKER_THREADS", "0")
        .env("SLEET_METRICS_PORT", port.to_string())
        .arg("--health-check")
        .output()
        .expect("sleet binary should execute");

    server.join().expect("responder thread should succeed");
    assert_eq!(
        output.status.code(),
        Some(0),
        "expected exit 0, stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn health_check_reports_connection_failure_without_tokio_runtime() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("ephemeral listener should bind");
    let port = listener
        .local_addr()
        .expect("listener should have local address")
        .port();
    drop(listener);

    // Zero worker threads causes Tokio runtime initialization to panic (exit 101).
    let output = Command::new(env!("CARGO_BIN_EXE_sleet"))
        .env("TOKIO_WORKER_THREADS", "0")
        .env("SLEET_METRICS_PORT", port.to_string())
        .arg("--health-check")
        .output()
        .expect("sleet binary should execute");

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("health check failed: connection failed"),
        "expected connection failure message, got: {stderr}"
    );
}
