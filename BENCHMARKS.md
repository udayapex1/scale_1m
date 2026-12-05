# ApexScale benchmarks

## Setup (common)
- Date: 2026-11-28 to 2026-11-29
- Commit: <git rev-parse --short HEAD>
- Hardware: Lenovo Ideapad 520, 8 logical cores, 7.5 GB RAM (server and load generator on the same machine)
- OS/kernel: <uname -r> | Rust: <rustc --version>
- Endpoint: GET /health, 15 byte JSON
- Load tool: wrk, 30s runs, --latency (exceptions noted per section)
- Server: RUST_LOG=off (exceptions noted per section)

## 1. Connections sweep (build UNVERIFIED, -t2, no counter)

| Connections | RPS     | p50     | p99     |
|-------------|---------|---------|---------|
| 10          | 78,225  | 109 µs  | 390 µs  |
| 50          | 86,488  | 406 µs  | 1.63 ms |
| 100         | 110,397 | 596 µs  | 2.14 ms |
| 500         | 108,868 | 2.54 ms | 7.43 ms |

- Errors: 0
- RPS flat after c100, p99 keeps rising (saturation). All 8 cores ~75-85%.

## 2. Release build (verified via /proc/PID/exe), c100

| Run                  | RPS     | p50    | p99     |
|----------------------|---------|--------|---------|
| wrk -t2 run 1        | 104,151 | 616 µs | 2.04 ms |
| wrk -t2 run 2        | 104,849 | 619 µs | 2.06 ms |
| wrk -t2 (during top) | 100,842 | 638 µs | 2.40 ms |
| wrk -t4              | 109,619 | 703 µs | 3.29 ms |

- Release vs earlier sweep: no clear gain. Handler is trivial, time goes to kernel networking.
- CPU during -t2: apexscale ~327%, wrk ~191%, idle ~30%. sy 29.5% + si 12.6% > us 26.3%.
- CPU during -t4: idle ~11%, us 38%, sy 35%, si 15%. Laptop saturated, wrk shares the CPU.

## 3. Keep-alive off (release, c100, -H "Connection: close")
- 18,078 RPS, p50 1.07 ms, p99 5.70 ms, no socket errors
- ~5.8x lower throughput than keep-alive ON (~104k). Connection churn cost.

## 4. Logging ON (DEBUG, VS Code terminal, with counter, build unverified)
- 2,843 RPS, avg latency 46 ms, max 557 ms
- Logs on = ~36x drop. Includes terminal rendering cost.

## 5. Request counter (Arc<AtomicU64> + middleware)
- Correctness: /metrics showed 963,825 vs wrk 963,738 (+2 curls). Gap < 100 connections, OK.
- Throughput: 96,243 RPS (single 10s run, no --latency), ~7-8% below ~104k.
- Counter cost: unverified. Need A/B runs (alternating) before claiming contention.

## 6. Stage 2 gate: 1,000 RPS for 10 min (release, RUST_LOG=off, oha -q 1000 -c 50 -z 10m)
- Achieved: 1000.003 RPS, 600,001 responses, all 200
- Latency: p50 0.17 ms, p99 0.48 ms, p99.9 1.58 ms, max 13.09 ms
- Errors: 2 requests aborted at the deadline (end of test, not server errors)
- Memory/CPU stability: not measured (no ps readings taken during the run)
- Dominant resource: CPU very low at this rate, big headroom. Limit at max load is kernel networking, not handler code.

## 7. Stage 3: CPU profile (cargo flamegraph, perf)

Method: `cargo flamegraph --release` (debug = true in release profile), perf sampling the server process only (wrk not included), wrk -t2 -c100 against /health. Shares below are inclusive percentages of the server's own CPU samples, computed without double counting nested frames. Profiling adds overhead, so RPS during these runs is not a baseline.

### 7a. Run A: logs presumed ON (not confirmed), no frame pointers
- tty_write: 21.5% of samples. The server was writing to the terminal.
- Kernel syscalls ~77%, writev 27.7%, futex 14.2%, recvfrom 5.4%.
- Conclusion: confirms the logging cost seen in section 4.

### 7b. Run B: RUST_LOG=off, frame pointers on (-C force-frame-pointers=yes), -F 499

| Where the server's CPU time goes | Share |
|----------------------------------|-------|
| Kernel syscalls (total)          | 68%   |
| writev (send response)           | 54%   |
| - tcp_sendmsg                    | 47%   |
| - loopback receive in softirq (net_rx_action) | 21% |
| recvfrom (read request)          | 8.6%  |
| malloc / free                    | ~13% (up to ~17% counting variants) |
| memmove / memcpy                 | 3.3%  |
| futex (Tokio thread park/wake)   | 2.3%  |
| tty_write                        | 0.0%  |

- Shares from A and B are not directly comparable: removing tty_write changes the denominator.
- About two thirds of server CPU is in the kernel, mostly sending the response. On loopback the send call also runs the receiver's TCP processing.
- Allocation is the largest user-space cost. Callers are not identified.
- Even removing all user-space work would cut server CPU by roughly 30% at most (Amdahl), and less in RPS because wrk shares the same CPU.

### Limitations
- Single run per profile, wrk on the same machine as the server.
- User-space stacks are truncated: libc has no frame pointers, so writev, recv, malloc and free appear directly under the worker thread. axum, hyper and tokio frames appear in only ~4.7% of samples. The caller of malloc is unknown.
- clock_gettime at 1.7% may come from TraceLayer latency timing. This is a guess, not confirmed.

### Next experiments (one change at a time, 3 runs each, wrk -t2 -c100 -d20s --latency)
1. Baseline
2. Remove TraceLayer
3. Remove counter middleware
4. Replace Json<Health> with a static response and check whether malloc share drops
- Treat differences under ~5% as noise (single-config runs varied by ~5% on this laptop).

## Takeaways
- Concurrency: throughput saturates around c100, p99 keeps rising after.
- Release build did not help here, kernel networking dominates.
- Logging (up to ~36x) and connection churn (~5.8x) cost far more than the handler.
- Profile with logs off: ~68% of server CPU is kernel syscalls, ~13% allocation, application code is small.
- Single laptop ceiling is ~100-110k RPS. A separate load generator is needed to go beyond.

## 9. A/B: counter and static health, 20 runs, release, RUST_LOG=off, wrk -t2 -c100 -d20s, CPU/request from /proc/PID/stat

Configs (TraceLayer ON in all, verified with md5sum and /metrics): A and A2 = same binary (Json health, counter ON, used as noise control), C = Json health, counter OFF, D = static health, counter ON, E = static health, counter OFF.

| Config | RPS avg | CPU/request avg | CPU/request range | p99 avg |
|--------|---------|-----------------|-------------------|---------|
| A      | 78.5k   | 46.4 us         | 41.5 - 51.0       | 2.62 ms |s
| A2     | 76.7k   | 47.2 us         | 46.4 - 48.4       | 2.91 ms |
| C      | 76.1k   | 43.5 us         | 42.3 - 44.8       | 2.83 ms |
| D      | 76.3k   | 43.2 us         | 42.1 - 44.7       | 2.49 ms |
| E      | 63.9k   | 46.8 us         | 42.6 - 50.5       | 5.23 ms |

- Noise floor: A vs A2 (identical binary) differ by 1.7% in mean CPU/request, but single runs vary by up to ~23%. Judge by 4-run means only.
- C and D look ~7% cheaper per request than the pooled A/A2 (about 3 standard errors). RPS did not improve, probably because wrk shares the CPU (not tested).
- E is inconsistent (1 good run, 3 bad runs with p99 5-7 ms) and did not show the combined gain. Order was confounded: E always ran in the middle of each pass, A/A2 at the edges. No conclusion about E.
- Conclusion: removing the counter or the Json allocation gives at most ~7% CPU/request on this endpoint. Not a dominant cost; kernel networking (68% in the flamegraph) is.
- CPU governor during this test: not recorded.
- Next time: randomize run order per round.