# ApexScale

ApexScale is a small asynchronous HTTP service written in Rust. It uses Tokio and Axum, with Tower HTTP request tracing. The project is currently a minimal service and a workspace for measuring the cost of HTTP handling, logging, request counting, and network I/O.

## Requirements

- Rust and Cargo (edition 2024)

## Run

Start the service with:

```sh
cargo run --release
```

The server listens on `0.0.0.0:8080`. For development, omit `--release`. Logging uses the `RUST_LOG` environment variable; when it is unset, the service uses `info,tower_http=debug`.

```sh
RUST_LOG=off cargo run --release
```

## HTTP endpoints

| Method | Path | Response |
| --- | --- | --- |
| `GET` | `/health` | `200 OK` with `{"status":"ok"}`; a liveness check. |
| `GET` | `/ready` | `200 OK` with `{"status":"ready"}` while the process is accepting work. Returns `503 Service Unavailable` with `{"status":"draining"}` after a shutdown signal. |
| `GET` | `/metrics` | Plain text in the form `requests_total N`. |

The request counter middleware is present in `src/main.rs` but is currently disabled in the router. As a result, `/metrics` currently reports `requests_total 0`. To count requests, enable the `from_fn_with_state` middleware layer in `main`.

On Ctrl-C or SIGTERM, the service marks itself unready and Axum performs graceful shutdown. HTTP requests are traced through Tower HTTP; trace output depends on the configured log filter.

## Project layout

- `src/main.rs` — application state, routes, request-counting middleware, logging setup, listener, and shutdown handling.
- `BENCHMARKS.md` — recorded throughput, latency, logging, and CPU profiling experiments, including their setup and limitations.

## Benchmark notes

The benchmark document records experiments against `/health`. Results are specific to the documented laptop and loopback setup; they are measurements, not performance guarantees. In those runs, throughput leveled off around 100,000–110,000 requests per second, with kernel networking and shared load-generator CPU accounting for much of the cost. Keep-alive, logging, and the optional request counter materially affect results. See [BENCHMARKS.md](BENCHMARKS.md) for details and caveats.
