//! IPC 往返延迟真实测量（P7-06 性能基线，非验收阈值）。
//!
//! ```powershell
//! cargo test -p astra-plugin-host --test bench -- --nocapture
//! ```
//!
//! 输出为真实测量值，不设定通过/失败阈值；目标设备与性能预算见
//! `docs/reports/performance-baseline.md`。

use std::time::{Duration, Instant};

use astra_plugin_process::host_client::PluginHostClient;
use astra_plugin_process::transport::bind_loopback;

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let scaled = ((sorted.len() - 1) as f64) * p;
    let index = (scaled.round() as usize).min(sorted.len() - 1);
    sorted[index]
}

#[test]
fn measure_ipc_roundtrip_latency() {
    let (listener, _addr) = bind_loopback().expect("bind loopback");
    let host_exe = std::path::Path::new(env!("CARGO_BIN_EXE_astra-plugin-host"));
    let mut client = PluginHostClient::spawn(
        listener,
        host_exe,
        "com.astra.bench",
        99,
        Duration::from_secs(5),
    )
    .expect("spawn and handshake");

    // 预热 3 次，排除首次连接/调度抖动。
    for _ in 0..3 {
        client
            .request("workspace.read", serde_json::json!({ "path": "warmup" }))
            .expect("warmup");
    }

    const N: usize = 30;
    let mut samples = Vec::with_capacity(N);
    for i in 0..N {
        let start = Instant::now();
        let response = client
            .request(
                "workspace.read",
                serde_json::json!({ "path": "bench", "seq": i }),
            )
            .expect("request");
        assert!(response.ok);
        samples.push(start.elapsed());
    }
    samples.sort();
    let min = samples[0];
    let median = percentile(&samples, 0.50);
    let p95 = percentile(&samples, 0.95);
    let max = samples[N - 1];
    let total: Duration = samples.iter().sum();
    let avg = total / N as u32;

    eprintln!(
        "[perf] IPC loopback roundtrip (N={N}): min={min:?} avg={avg:?} median={median:?} p95={p95:?} max={max:?}"
    );
    client.shutdown().expect("shutdown");
}
