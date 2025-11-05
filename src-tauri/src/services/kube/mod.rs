pub mod client;
pub mod resources;
pub mod operations;
pub mod watchers;
pub mod observability;
pub mod session;

pub use client::KubeClient;
pub use operations::{KubeOperations, ConnectionConfig};
pub use watchers::{WatchManager, WatchConfig};
pub use observability::{MetricsRecorder, TracingUtils, PerformanceProfiler, HealthChecker, AlertManager, ObservabilityConfig};
pub use session::{KubeSession, SessionStatus, WatcherSnapshot, SessionStorage, FileSessionStorage, RecoveryStrategy, SessionManager};
pub use resources::pods::{PodOperations, PodScaleSpec, PodExecSpec, PodLogSpec};
pub use resources::deployments::{DeploymentOperations, DeploymentScaleSpec, DeploymentRollbackSpec, DeploymentStatusSpec};