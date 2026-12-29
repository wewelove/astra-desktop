# Astra Desktop 性能基准报告（P7-06）

**更新日期：** 2026-12-29  
**关联：** `实施规划.md` §14.2 P7-06 / §14.4 验收标准  
**约束：** §14.2 要求「先定义目标设备和性能预算，再设定验收阈值，不要在没有基准的情况下编造性能目标」。本报告给出**真实测量基线**，不设阈值、不作达标声明。

---

## 1. 目标设备与预算

**尚未定义。** 当前没有指定的目标设备档位（CPU/内存/GPU）与性能预算文档，因此**不设定任何性能验收阈值**。

---

## 2. 已真实测量的数据

测量环境：Windows 11 Pro 10.0.26300，Rust 1.100.1，gpui-kit 1.0.0 / gpui-shell 1.0.0 / gpui 0.3.0，本地开发机（具体 CPU/GPU 型号未固定，故不据此设定跨设备预算）。

| 项目 | 实测数据 | 条件与方法 |
|---|---|---|
| release 二进制大小 | `astra-desktop.exe` 22.61 MiB；`astra-plugin-host.exe` 0.37 MiB；`astra-plugin-tools.exe` 0.30 MiB | `cargo build --release`，2026-12-29 |
| debug 二进制大小 | 约 59 MiB | P0-06 实测（P0 阶段，历史数据） |
| 启动编排耗时（不含 GUI） | 中位数 **6.37 ms**（min 4.85 ms / max 22.92 ms，N=10） | `astra-application` `run_startup`，含 diagnostics/config/storage/events/workspace/plugins 发现；`cargo test -p astra-application measure_startup_orchestration_duration -- --nocapture` |
| IPC loopback 往返延迟 | 中位数 **77.5 µs**（min 62.9 µs / avg 77.26 µs / p95 91.6 µs / max 110.6 µs，N=30，预热 3 次） | 真实 `astra-plugin-host` 子进程 + `PluginHostClient::request("workspace.read")`；`cargo test -p astra-plugin-host --test bench -- --nocapture` |
| 冷启动到窗口首次可见 | 未实测 | 需 GUI 计时 |
| 内存占用（RSS） | 未实测 | 需长时间 GUI 运行采集 |
| 插件加载/卸载时间 | 未实测 | 需 GUI + Shell Runtime 计时 |
| 大量插件/面板性能、帧耗时/FPS | 未实测 | 需目标设备与 GUI 基准 |
| 长时间运行稳定性 | 未实测 | 需数小时连续运行 |

测量代码：`apps/plugin-host/tests/bench.rs`、`crates/astra-application/src/context.rs::measure_startup_orchestration_duration`。两者只输出测量值，不含阈值断言，不会造成 CI 在无预算情况下误报失败。

---

## 3. 可复现的测量方法（剩余项）

- 冷启动：从进程创建到窗口首次可见，重复 N 次取中位数。
- 内存：进程稳定后 RSS（Windows Working Set / macOS rss / Linux VmRSS）。
- 插件加载/卸载：在 `ShellRuntimeOwner::load` 与面板卸载前后计时。
- 大量插件/面板：脚本生成 N 个面板，记录帧时间与内存。
- 长时间运行：连续运行若干小时，观察内存增长与错误日志。

---

## 4. 结论
已取得 release 体积、启动编排耗时与 IPC 延迟三项真实基线；因目标设备与预算未定义，**不设定验收阈值，不作达标声明**。其余项目 `not-validated`。
