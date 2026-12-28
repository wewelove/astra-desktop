//! Astra Desktop 应用内部事件系统。
//!
//! 提供明确的事件所有权（事件拥有数据，处理器借用引用）、订阅取消机制、
//! 有界事件队列与处理器错误传播。不依赖 GPUI / UI 事件组件（§2.3），
//! 也不向插件开放无限制的内部事件访问权（§3.4）。

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use astra_core::{AstraError, Id};

/// 默认有界队列容量。
const DEFAULT_MAX_QUEUE: usize = 1024;

/// 事件种类（订阅按种类匹配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// 应用已启动。
    ApplicationStarted,
    /// 应用正在停止。
    ApplicationStopping,
    /// 工作区发生变化。
    WorkspaceChanged,
    /// 窗口被创建。
    WindowCreated,
    /// 窗口被关闭。
    WindowClosed,
    /// 插件已加载。
    PluginLoaded,
    /// 插件已启用。
    PluginEnabled,
    /// 插件已禁用。
    PluginDisabled,
    /// 插件已卸载。
    PluginUnloaded,
    /// 权限发生变化。
    PermissionChanged,
    /// 主题发生变化。
    ThemeChanged,
}

/// 应用内部事件。
///
/// 事件拥有自身数据；分发时处理器只借用引用，因此所有权清晰（§3.4）。
#[derive(Clone, Debug, PartialEq)]
pub enum AppEvent {
    /// 应用已启动。
    ApplicationStarted,
    /// 应用正在停止。
    ApplicationStopping,
    /// 工作区发生变化。
    WorkspaceChanged {
        /// 变化的工作区 ID。
        workspace_id: Id,
    },
    /// 窗口被创建。
    WindowCreated {
        /// 窗口 ID。
        window_id: Id,
    },
    /// 窗口被关闭。
    WindowClosed {
        /// 窗口 ID。
        window_id: Id,
    },
    /// 插件已加载。
    PluginLoaded {
        /// 插件 ID。
        plugin_id: Id,
    },
    /// 插件已启用。
    PluginEnabled {
        /// 插件 ID。
        plugin_id: Id,
    },
    /// 插件已禁用。
    PluginDisabled {
        /// 插件 ID。
        plugin_id: Id,
    },
    /// 插件已卸载。
    PluginUnloaded {
        /// 插件 ID。
        plugin_id: Id,
    },
    /// 权限发生变化。
    PermissionChanged {
        /// 受影响的插件 ID。
        plugin_id: Id,
    },
    /// 主题发生变化。
    ThemeChanged,
}

impl AppEvent {
    /// 返回该事件的种类（用于订阅匹配）。
    pub fn kind(&self) -> EventKind {
        match self {
            Self::ApplicationStarted => EventKind::ApplicationStarted,
            Self::ApplicationStopping => EventKind::ApplicationStopping,
            Self::WorkspaceChanged { .. } => EventKind::WorkspaceChanged,
            Self::WindowCreated { .. } => EventKind::WindowCreated,
            Self::WindowClosed { .. } => EventKind::WindowClosed,
            Self::PluginLoaded { .. } => EventKind::PluginLoaded,
            Self::PluginEnabled { .. } => EventKind::PluginEnabled,
            Self::PluginDisabled { .. } => EventKind::PluginDisabled,
            Self::PluginUnloaded { .. } => EventKind::PluginUnloaded,
            Self::PermissionChanged { .. } => EventKind::PermissionChanged,
            Self::ThemeChanged => EventKind::ThemeChanged,
        }
    }
}

static NEXT_SUBSCRIPTION: AtomicU64 = AtomicU64::new(1);

/// 订阅句柄，用于取消订阅（§3.4 要求订阅取消机制）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SubscriptionId(u64);

/// 事件处理器类型。
///
/// 返回 `Result` 以支持异步/失败订阅的错误处理（§3.4）。
pub type EventHandler = Box<dyn Fn(&AppEvent) -> Result<(), AstraError> + Send + Sync>;

/// 应用内部事件总线。
#[derive(Default)]
pub struct EventBus {
    handlers: HashMap<EventKind, Vec<(SubscriptionId, EventHandler)>>,
    queue: VecDeque<AppEvent>,
    max_queue: usize,
}

impl std::fmt::Debug for EventBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventBus")
            .field("subscriptions", &self.handlers.len())
            .field("queue_len", &self.queue.len())
            .field("max_queue", &self.max_queue)
            .finish()
    }
}

impl EventBus {
    /// 创建事件总线（默认队列容量 1024）。
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
            queue: VecDeque::new(),
            max_queue: DEFAULT_MAX_QUEUE,
        }
    }

    /// 设置有界队列容量（§3.4 避免无界事件队列）。
    pub fn with_max_queue(mut self, max_queue: usize) -> Self {
        self.max_queue = max_queue;
        self
    }

    /// 订阅某类事件，返回可用于取消的句柄。
    pub fn subscribe(&mut self, kind: EventKind, handler: EventHandler) -> SubscriptionId {
        let id = SubscriptionId(NEXT_SUBSCRIPTION.fetch_add(1, Ordering::Relaxed));
        self.handlers.entry(kind).or_default().push((id, handler));
        id
    }

    /// 取消订阅；若句柄有效返回 `true`。
    pub fn unsubscribe(&mut self, id: SubscriptionId) -> bool {
        for handlers in self.handlers.values_mut() {
            if let Some(position) = handlers
                .iter()
                .position(|(subscription, _)| *subscription == id)
            {
                let _ = handlers.remove(position);
                return true;
            }
        }
        false
    }

    /// 发布事件：先分发给订阅者，再记入有界队列。
    ///
    /// 第一个失败的处理器会中止分发并返回其错误（§3.4 异步订阅错误处理）。
    /// 队列满时丢弃最旧事件，保证队列有界。
    pub fn publish(&mut self, event: AppEvent) -> Result<(), AstraError> {
        if let Some(handlers) = self.handlers.get(&event.kind()) {
            for (_, handler) in handlers {
                handler(&event)?;
            }
        }
        if self.queue.len() == self.max_queue {
            self.queue.pop_front();
        }
        self.queue.push_back(event);
        Ok(())
    }

    /// 返回当前队列长度。
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// 排空并返回队列中的事件。
    pub fn drain(&mut self) -> Vec<AppEvent> {
        self.queue.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use astra_core::{ErrorCategory, ErrorCode};

    use super::*;

    fn event_error(diagnostic: &str) -> AstraError {
        AstraError::new(
            ErrorCode::new(ErrorCategory::Event, 1),
            "事件处理失败",
            diagnostic,
        )
    }

    #[test]
    fn event_kind_maps_all_variants() {
        let id = Id::from_u64(1);
        assert_eq!(
            AppEvent::ApplicationStarted.kind(),
            EventKind::ApplicationStarted
        );
        assert_eq!(
            AppEvent::ApplicationStopping.kind(),
            EventKind::ApplicationStopping
        );
        assert_eq!(
            AppEvent::WorkspaceChanged { workspace_id: id }.kind(),
            EventKind::WorkspaceChanged
        );
        assert_eq!(
            AppEvent::WindowCreated { window_id: id }.kind(),
            EventKind::WindowCreated
        );
        assert_eq!(
            AppEvent::WindowClosed { window_id: id }.kind(),
            EventKind::WindowClosed
        );
        assert_eq!(
            AppEvent::PluginLoaded { plugin_id: id }.kind(),
            EventKind::PluginLoaded
        );
        assert_eq!(
            AppEvent::PluginEnabled { plugin_id: id }.kind(),
            EventKind::PluginEnabled
        );
        assert_eq!(
            AppEvent::PluginDisabled { plugin_id: id }.kind(),
            EventKind::PluginDisabled
        );
        assert_eq!(
            AppEvent::PluginUnloaded { plugin_id: id }.kind(),
            EventKind::PluginUnloaded
        );
        assert_eq!(
            AppEvent::PermissionChanged { plugin_id: id }.kind(),
            EventKind::PermissionChanged
        );
        assert_eq!(AppEvent::ThemeChanged.kind(), EventKind::ThemeChanged);
    }

    #[test]
    fn subscribe_and_publish_dispatches() {
        let mut bus = EventBus::new();
        let count = Arc::new(Mutex::new(0));
        let counter = Arc::clone(&count);
        bus.subscribe(
            EventKind::ApplicationStarted,
            Box::new(move |_| {
                *counter.lock().expect("lock") += 1;
                Ok(())
            }),
        );
        bus.publish(AppEvent::ApplicationStarted).expect("publish");
        assert_eq!(*count.lock().expect("lock"), 1);
    }

    #[test]
    fn unsubscribe_stops_delivery() {
        let mut bus = EventBus::new();
        let count = Arc::new(Mutex::new(0));
        let counter = Arc::clone(&count);
        let id = bus.subscribe(
            EventKind::ThemeChanged,
            Box::new(move |_| {
                *counter.lock().expect("lock") += 1;
                Ok(())
            }),
        );
        assert!(bus.unsubscribe(id));
        bus.publish(AppEvent::ThemeChanged).expect("publish");
        assert_eq!(*count.lock().expect("lock"), 0);
        assert!(!bus.unsubscribe(id));
    }

    #[test]
    fn queue_is_bounded() {
        let mut bus = EventBus::new().with_max_queue(2);
        for _ in 0..5 {
            bus.publish(AppEvent::ThemeChanged).expect("publish");
        }
        assert_eq!(bus.queue_len(), 2);
    }

    #[test]
    fn handler_error_propagates() {
        let mut bus = EventBus::new();
        bus.subscribe(
            EventKind::ThemeChanged,
            Box::new(|_| Err(event_error("handler failed"))),
        );
        let err = bus
            .publish(AppEvent::ThemeChanged)
            .expect_err("handler error must propagate");
        assert_eq!(err.code().category(), ErrorCategory::Event);
    }

    #[test]
    fn drain_empties_queue() {
        let mut bus = EventBus::new();
        bus.publish(AppEvent::ApplicationStarted).expect("publish");
        let events = bus.drain();
        assert_eq!(events.len(), 1);
        assert_eq!(bus.queue_len(), 0);
    }
}
