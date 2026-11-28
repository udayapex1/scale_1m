# Stage 1 baseline (debug build)

- Date: 2026-11-28
- Commit: <git rev-parse --short HEAD ka output>
- Hardware: Lenovo Ideapad 520, 8 logical cores, 7.5 GB RAM (server aur wrk same machine)
- Build: debug (cargo run), RUST_LOG=off
- Endpoint: GET /health, ~15 byte JSON
- Tool: wrk -t2 -d30s --latency

| Connections | RPS     | p50    | p99    |
|-------------|---------|--------|--------|
| 10          | 78,225  | 109 µs | 390 µs |
| 50          | 86,488  | 406 µs | 1.63 ms|
| 100         | 110,397 | 596 µs | 2.14 ms|
| 500         | 108,868 | 2.54 ms| 7.43 ms|

- Errors: 0
- Observation: RPS flat after c100, p99 keeps rising (saturation). All 8 cores ~75-85% during test, wrk shares the CPU.
- Next to investigate: release build, then keep-alive on/off.