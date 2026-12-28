//! 子进程生命周期与故障恢复状态机（P6-04、P6-06）。
//!
//! 纯逻辑：不实际 spawn 进程、不做网络 I/O（传输实现依赖 ADR 选型确认）。
//! 负责进程状态、崩溃检测、心跳超时判定、重启策略、重复请求检测、
//! 主程序退出时的清理决策。可独立单元测试。

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// 子进程状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessState {
    /// 正在启动。
    Starting,
    /// 运行中。
    Running,
    /// 心跳超时/无响应。
    Unresponsive,
    /// 已崩溃（非正常退出）。
    Crashed,
    /// 正在关闭。
    Stopping,
    /// 已停止（正常退出）。
    Stopped,
}

impl ProcessState {
    /// 返回该状态是否仍在运行（需要心跳/资源）。
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Unresponsive)
    }
}

/// 重启策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestartPolicy {
    /// 从不自动重启。
    Never,
    /// 崩溃时自动重启，最多 `max_attempts` 次。
    OnCrash { max_attempts: u32 },
}

/// 进程记录。
#[derive(Clone, Debug)]
pub struct ProcessRecord {
    pub plugin_id: String,
    pub instance_id: u64,
    pub state: ProcessState,
    pub restart_policy: RestartPolicy,
    pub restart_count: u32,
    pub started_at: Instant,
    pub last_heartbeat: Instant,
}

/// 监控动作（由上层执行真实 spawn/kill）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupervisorAction {
    /// 无需动作。
    None,
    /// 启动子进程。
    Spawn,
    /// 重启子进程。
    Restart,
    /// 终止子进程并清理资源。
    KillAndCleanup,
}

/// 子进程监控器（纯状态机）。
#[derive(Debug)]
pub struct ProcessSupervisor {
    processes: HashMap<u64, ProcessRecord>,
    heartbeat_timeout: Duration,
    seen_requests: HashSet<u64>,
}

impl Default for ProcessSupervisor {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessSupervisor {
    pub fn new() -> Self {
        Self {
            processes: HashMap::new(),
            heartbeat_timeout: Duration::from_secs(5),
            seen_requests: HashSet::new(),
        }
    }

    pub fn with_heartbeat_timeout(timeout: Duration) -> Self {
        Self {
            heartbeat_timeout: timeout,
            ..Self::new()
        }
    }

    /// 注册一个处于 `Starting` 状态的插件进程。
    pub fn register(
        &mut self,
        plugin_id: impl Into<String>,
        instance_id: u64,
        restart_policy: RestartPolicy,
    ) -> SupervisorAction {
        let now = Instant::now();
        self.processes.insert(
            instance_id,
            ProcessRecord {
                plugin_id: plugin_id.into(),
                instance_id,
                state: ProcessState::Starting,
                restart_policy,
                restart_count: 0,
                started_at: now,
                last_heartbeat: now,
            },
        );
        SupervisorAction::Spawn
    }

    /// 握手成功后标记为 `Running`。
    pub fn mark_running(&mut self, instance_id: u64) -> bool {
        if let Some(record) = self.processes.get_mut(&instance_id) {
            record.state = ProcessState::Running;
            record.last_heartbeat = Instant::now();
            true
        } else {
            false
        }
    }

    /// 收到心跳：刷新时间戳；若之前为 Unresponsive 则恢复 Running。
    pub fn heartbeat(&mut self, instance_id: u64) -> bool {
        if let Some(record) = self.processes.get_mut(&instance_id) {
            record.last_heartbeat = Instant::now();
            if record.state == ProcessState::Unresponsive {
                record.state = ProcessState::Running;
            }
            true
        } else {
            false
        }
    }

    /// 检测心跳超时：把超时进程标记为 `Unresponsive`，返回需要处理的实例 ID。
    pub fn detect_heartbeat_timeouts(&mut self) -> Vec<u64> {
        let now = Instant::now();
        self.processes
            .values_mut()
            .filter(|r| {
                r.state == ProcessState::Running
                    && now.duration_since(r.last_heartbeat) >= self.heartbeat_timeout
            })
            .map(|r| {
                r.state = ProcessState::Unresponsive;
                r.instance_id
            })
            .collect()
    }

    /// 标记崩溃，并按重启策略决定动作。
    pub fn mark_crashed(&mut self, instance_id: u64) -> SupervisorAction {
        let Some(record) = self.processes.get_mut(&instance_id) else {
            return SupervisorAction::None;
        };
        record.state = ProcessState::Crashed;
        match record.restart_policy {
            RestartPolicy::Never => SupervisorAction::KillAndCleanup,
            RestartPolicy::OnCrash { max_attempts } => {
                if record.restart_count < max_attempts {
                    record.restart_count += 1;
                    record.state = ProcessState::Starting;
                    SupervisorAction::Restart
                } else {
                    SupervisorAction::KillAndCleanup
                }
            }
        }
    }

    /// 正常关闭进程。
    pub fn shutdown(&mut self, instance_id: u64) -> SupervisorAction {
        if let Some(record) = self.processes.get_mut(&instance_id) {
            record.state = ProcessState::Stopping;
            SupervisorAction::KillAndCleanup
        } else {
            SupervisorAction::None
        }
    }

    /// 主程序退出：所有仍在运行的进程都需要清理。
    pub fn shutdown_all(&mut self) -> Vec<u64> {
        let ids: Vec<u64> = self
            .processes
            .values()
            .filter(|r| r.state.is_live())
            .map(|r| r.instance_id)
            .collect();
        for id in &ids {
            if let Some(record) = self.processes.get_mut(id) {
                record.state = ProcessState::Stopping;
            }
        }
        ids
    }

    /// 重复请求检测：首次见到返回 false，重复返回 true。
    pub fn is_duplicate_request(&mut self, request_id: u64) -> bool {
        !self.seen_requests.insert(request_id)
    }

    /// 查询进程状态。
    pub fn state_of(&self, instance_id: u64) -> Option<ProcessState> {
        self.processes.get(&instance_id).map(|r| r.state)
    }

    /// 查询进程记录。
    pub fn record(&self, instance_id: u64) -> Option<&ProcessRecord> {
        self.processes.get(&instance_id)
    }

    /// 清理已停止进程的记录（资源释放确认）。
    pub fn cleanup_stopped(&mut self, instance_id: u64) -> bool {
        self.processes
            .get(&instance_id)
            .is_some_and(|r| r.state == ProcessState::Stopping || r.state == ProcessState::Stopped)
            && self.processes.remove(&instance_id).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_then_mark_running() {
        let mut sup = ProcessSupervisor::new();
        assert_eq!(
            sup.register("com.astra.a", 1, RestartPolicy::Never),
            SupervisorAction::Spawn
        );
        assert_eq!(sup.state_of(1), Some(ProcessState::Starting));
        assert!(sup.mark_running(1));
        assert_eq!(sup.state_of(1), Some(ProcessState::Running));
    }

    #[test]
    fn crash_with_never_policy_cleans_up() {
        let mut sup = ProcessSupervisor::new();
        sup.register("com.astra.a", 1, RestartPolicy::Never);
        sup.mark_running(1);
        assert_eq!(sup.mark_crashed(1), SupervisorAction::KillAndCleanup);
        assert_eq!(sup.state_of(1), Some(ProcessState::Crashed));
    }

    #[test]
    fn crash_with_restart_policy_restarts_until_limit() {
        let mut sup = ProcessSupervisor::new();
        sup.register("com.astra.a", 1, RestartPolicy::OnCrash { max_attempts: 2 });
        sup.mark_running(1);
        assert_eq!(sup.mark_crashed(1), SupervisorAction::Restart);
        assert_eq!(sup.record(1).unwrap().restart_count, 1);
        sup.mark_running(1);
        assert_eq!(sup.mark_crashed(1), SupervisorAction::Restart);
        assert_eq!(sup.record(1).unwrap().restart_count, 2);
        sup.mark_running(1);
        assert_eq!(sup.mark_crashed(1), SupervisorAction::KillAndCleanup);
    }

    #[test]
    fn heartbeat_timeout_detected_and_recovered() {
        let mut sup = ProcessSupervisor::with_heartbeat_timeout(Duration::from_millis(1));
        sup.register("com.astra.a", 1, RestartPolicy::Never);
        sup.mark_running(1);
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(sup.detect_heartbeat_timeouts(), vec![1]);
        assert_eq!(sup.state_of(1), Some(ProcessState::Unresponsive));
        assert!(sup.heartbeat(1));
        assert_eq!(sup.state_of(1), Some(ProcessState::Running));
    }

    #[test]
    fn shutdown_all_cleans_live_processes() {
        let mut sup = ProcessSupervisor::new();
        sup.register("com.astra.a", 1, RestartPolicy::Never);
        sup.register("com.astra.b", 2, RestartPolicy::Never);
        sup.mark_running(1);
        let mut ids = sup.shutdown_all();
        ids.sort();
        assert_eq!(ids, vec![1, 2]);
        assert!(sup.cleanup_stopped(1));
        assert!(sup.cleanup_stopped(2));
    }

    #[test]
    fn duplicate_request_detected() {
        let mut sup = ProcessSupervisor::new();
        assert!(!sup.is_duplicate_request(42));
        assert!(sup.is_duplicate_request(42));
        assert!(!sup.is_duplicate_request(43));
    }

    #[test]
    fn unknown_process_operations_are_noop() {
        let mut sup = ProcessSupervisor::new();
        assert_eq!(sup.mark_crashed(999), SupervisorAction::None);
        assert_eq!(sup.shutdown(999), SupervisorAction::None);
        assert!(!sup.mark_running(999));
        assert!(!sup.heartbeat(999));
    }
}
