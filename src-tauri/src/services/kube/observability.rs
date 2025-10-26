use crate::errors::kube_error::KubeResult;
use dashmap::DashMap;
use metrics::{counter, gauge, histogram};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, error, info, instrument, warn, Level};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// Configuration for observability features
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityConfig {
    pub metrics_enabled: bool,
    pub tracing_level: String,
    pub prometheus_port: Option<u16>,
    pub metrics_prefix: String,
    pub enable_histogram_buckets: bool,
    pub slow_query_threshold: Duration,
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            metrics_enabled: true,
            tracing_level: "INFO".to_string(),
            prometheus_port: Some(9090),
            metrics_prefix: "kube_service".to_string(),
            enable_histogram_buckets: true,
            slow_query_threshold: Duration::from_secs(5),
        }
    }
}

/// Metrics recorder for Kubernetes operations
#[derive(Clone)]
pub struct MetricsRecorder {
    config: ObservabilityConfig,
    operation_counts: Arc<DashMap<String, u64>>,
    error_counts: Arc<DashMap<String, u64>>,
    operation_durations: Arc<DashMap<String, Vec<Duration>>>,
    active_connections: Arc<DashMap<String, u64>>,
}

impl MetricsRecorder {
    pub fn new(config: ObservabilityConfig) -> Self {
        Self {
            config,
            operation_counts: Arc::new(DashMap::new()),
            error_counts: Arc::new(DashMap::new()),
            operation_durations: Arc::new(DashMap::new()),
            active_connections: Arc::new(DashMap::new()),
        }
    }

    /// Record a successful operation
    #[instrument(skip(self))]
    pub fn record_operation(&self, operation: &str, resource_type: &str, namespace: Option<&str>) {
        if !self.config.metrics_enabled {
            return;
        }

        let key = format!("{}_{}", operation, resource_type);
        *self.operation_counts.entry(key.clone()).or_insert(0) += 1;

        counter!(
            format!("{}_{}_total", self.config.metrics_prefix, operation),
            "resource_type" => resource_type.to_string(),
            "namespace" => namespace.unwrap_or("all").to_string()
        ).increment(1);

        debug!("Recorded operation: {} for resource: {} in namespace: {:?}", operation, resource_type, namespace);
    }

    /// Record an operation error
    #[instrument(skip(self))]
    pub fn record_error(&self, operation: &str, resource_type: &str, error_type: &str, namespace: Option<&str>) {
        if !self.config.metrics_enabled {
            return;
        }

        let key = format!("{}_{}_error", operation, resource_type);
        *self.error_counts.entry(key.clone()).or_insert(0) += 1;

        counter!(
            format!("{}_{}_errors_total", self.config.metrics_prefix, operation),
            "resource_type" => resource_type.to_string(),
            "error_type" => error_type.to_string(),
            "namespace" => namespace.unwrap_or("all").to_string()
        ).increment(1);

        error!("Recorded error: {} for operation: {} on resource: {} in namespace: {:?}", error_type, operation, resource_type, namespace);
    }

    /// Record operation duration
    #[instrument(skip(self))]
    pub fn record_duration(&self, operation: &str, resource_type: &str, duration: Duration, namespace: Option<&str>) {
        if !self.config.metrics_enabled {
            return;
        }

        let key = format!("{}_{}", operation, resource_type);
        self.operation_durations.entry(key.clone()).or_insert_with(Vec::new).push(duration);

        let duration_ms = duration.as_millis() as f64;

        histogram!(
            format!("{}_{}_duration_milliseconds", self.config.metrics_prefix, operation),
            "resource_type" => resource_type.to_string(),
            "namespace" => namespace.unwrap_or("all").to_string()
        ).record(duration_ms);

        if duration > self.config.slow_query_threshold {
            warn!("Slow operation detected: {} for resource {} took {:?}", operation, resource_type, duration);
        }

        debug!("Recorded duration: {:?} for operation: {} on resource: {}", duration, operation, resource_type);

        // DEBUG: Log cache size and active connections
        debug!("Cache size: {}, active connections: {}", self.operation_durations.len(), self.active_connections.len());
    }

    /// Record active connection count
    #[instrument(skip(self))]
    pub fn record_connection_count(&self, connection_type: &str, count: u64) {
        if !self.config.metrics_enabled {
            return;
        }

        self.active_connections.insert(connection_type.to_string(), count);

        gauge!(
            format!("{}_active_connections", self.config.metrics_prefix),
            "connection_type" => connection_type.to_string()
        ).set(count as f64);

        debug!("Recorded {} active connections of type: {}", count, connection_type);
    }

    /// Record cache hit/miss
    #[instrument(skip(self))]
    pub fn record_cache_access(&self, operation: &str, hit: bool) {
        if !self.config.metrics_enabled {
            return;
        }

        let metric_name = if hit { "cache_hits_total" } else { "cache_misses_total" };
        counter!(format!("{}_{}", self.config.metrics_prefix, metric_name)).increment(1);

        debug!("Recorded cache {} for operation: {}", if hit { "hit" } else { "miss" }, operation);
    }

    /// Record watch event
    #[instrument(skip(self))]
    pub fn record_watch_event(&self, resource_type: &str, event_type: &str, namespace: Option<&str>) {
        if !self.config.metrics_enabled {
            return;
        }

        counter!(
            format!("{}_watch_events_total", self.config.metrics_prefix),
            "resource_type" => resource_type.to_string(),
            "event_type" => event_type.to_string(),
            "namespace" => namespace.unwrap_or("all").to_string()
        ).increment(1);

        debug!("Recorded watch event: {} for resource: {} in namespace: {:?}", event_type, resource_type, namespace);
    }

    /// Get current metrics snapshot
    pub fn get_metrics_snapshot(&self) -> HashMap<String, serde_json::Value> {
        let mut snapshot = HashMap::new();

        // Operation counts
        for entry in self.operation_counts.iter() {
            snapshot.insert(format!("operation_{}", entry.key()), serde_json::json!(entry.value()));
        }

        // Error counts
        for entry in self.error_counts.iter() {
            snapshot.insert(format!("error_{}", entry.key()), serde_json::json!(entry.value()));
        }

        // Operation durations (summary statistics)
        for entry in self.operation_durations.iter() {
            let durations = entry.value();
            if !durations.is_empty() {
                let total: Duration = durations.iter().sum();
                let avg = total / durations.len() as u32;
                let min = durations.iter().min().unwrap();
                let max = durations.iter().max().unwrap();

                snapshot.insert(format!("duration_{}_avg_ms", entry.key()), serde_json::json!(avg.as_millis()));
                snapshot.insert(format!("duration_{}_min_ms", entry.key()), serde_json::json!(min.as_millis()));
                snapshot.insert(format!("duration_{}_max_ms", entry.key()), serde_json::json!(max.as_millis()));
            }
        }

        // Active connections
        for entry in self.active_connections.iter() {
            snapshot.insert(format!("connections_{}", entry.key()), serde_json::json!(entry.value()));
        }

        snapshot
    }
}

/// Tracing utilities for enhanced observability
pub struct TracingUtils;

impl TracingUtils {
    /// Initialize tracing with the given configuration
    pub fn init_tracing(config: &ObservabilityConfig) -> KubeResult<()> {
        let level = match config.tracing_level.to_uppercase().as_str() {
            "TRACE" => Level::TRACE,
            "DEBUG" => Level::DEBUG,
            "INFO" => Level::INFO,
            "WARN" => Level::WARN,
            "ERROR" => Level::ERROR,
            _ => Level::INFO,
        };

        let subscriber = tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .with_target(false)
                    .with_thread_ids(true)
                    .with_thread_names(true)
            )
            .with(
                tracing_subscriber::filter::LevelFilter::from_level(level)
            );

        subscriber.init();

        info!("Initialized tracing with level: {}", config.tracing_level);
        Ok(())
    }

    /// Create a span for operation timing
    pub fn create_operation_span(operation: &str, resource_type: &str, namespace: Option<&str>) -> tracing::Span {
        tracing::info_span!(
            "kube_operation",
            operation = operation,
            resource_type = resource_type,
            namespace = namespace.unwrap_or("all")
        )
    }

    /// Create a span for watch operations
    pub fn create_watch_span(resource_type: &str, namespace: Option<&str>) -> tracing::Span {
        tracing::info_span!(
            "kube_watch",
            resource_type = resource_type,
            namespace = namespace.unwrap_or("all")
        )
    }
}

/// Performance profiler for operations
pub struct PerformanceProfiler {
    config: ObservabilityConfig,
    active_spans: Arc<DashMap<String, (tracing::Span, Instant)>>,
}

impl PerformanceProfiler {
    pub fn new(config: ObservabilityConfig) -> Self {
        Self {
            config,
            active_spans: Arc::new(DashMap::new()),
        }
    }

    /// Start profiling an operation
    pub fn start_operation(&self, operation_id: String, operation: &str, resource_type: &str, namespace: Option<&str>) {
        let span = TracingUtils::create_operation_span(operation, resource_type, namespace);
        let start_time = Instant::now();

        let _enter = span.enter();
        self.active_spans.insert(operation_id, (span.clone(), start_time));

        debug!("Started profiling operation: {} for resource: {}", operation, resource_type);
    }

    /// End profiling an operation
    pub fn end_operation(&self, operation_id: String, metrics: &MetricsRecorder) -> Option<Duration> {
        if let Some((_key, (_span, start_time))) = self.active_spans.remove(&operation_id) {
            let duration = start_time.elapsed();

            // Record the duration in metrics
            metrics.record_duration("profile_operation", "performance", duration, None);

            debug!("Ended profiling operation: {} duration: {:?}", operation_id, duration);
            Some(duration)
        } else {
            warn!("Attempted to end profiling for unknown operation: {}", operation_id);
            None
        }
    }
}

/// Health checker for service components
#[derive(Clone)]
pub struct HealthChecker {
    component_status: Arc<DashMap<String, ComponentHealth>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentHealth {
    pub status: HealthStatus,
    pub last_check: chrono::DateTime<chrono::Utc>,
    pub message: Option<String>,
    pub metrics: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

impl HealthChecker {
    pub fn new() -> Self {
        Self {
            component_status: Arc::new(DashMap::new()),
        }
    }

    /// Update health status for a component
    pub fn update_health(&self, component: &str, status: HealthStatus, message: Option<String>, metrics: HashMap<String, serde_json::Value>) {
        let health = ComponentHealth {
            status: status.clone(),
            last_check: chrono::Utc::now(),
            message: message.clone(),
            metrics,
        };

        self.component_status.insert(component.to_string(), health.clone());

        match status {
            HealthStatus::Healthy => info!("Component {} is healthy", component),
            HealthStatus::Degraded => warn!("Component {} is degraded: {:?}", component, message.as_ref()),
            HealthStatus::Unhealthy => error!("Component {} is unhealthy: {:?}", component, message.as_ref()),
        }
    }

    /// Get health status for all components
    pub fn get_health_status(&self) -> HashMap<String, ComponentHealth> {
        self.component_status.iter()
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }

    /// Check if all components are healthy
    pub fn is_healthy(&self) -> bool {
        self.component_status.iter()
            .all(|entry| entry.value().status == HealthStatus::Healthy)
    }
}

/// Alert manager for critical events
pub struct AlertManager {
    alerts: Arc<DashMap<String, Vec<Alert>>>,
    config: ObservabilityConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub id: String,
    pub severity: AlertSeverity,
    pub message: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub component: String,
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AlertSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

impl AlertManager {
    pub fn new(config: ObservabilityConfig) -> Self {
        Self {
            alerts: Arc::new(DashMap::new()),
            config,
        }
    }

    /// Create a new alert
    pub fn create_alert(&self, component: &str, severity: AlertSeverity, message: String) -> String {
        let alert_id = format!("alert_{}_{}", component, chrono::Utc::now().timestamp_millis());
        let alert = Alert {
            id: alert_id.clone(),
            severity: severity.clone(),
            message,
            timestamp: chrono::Utc::now(),
            component: component.to_string(),
            resolved: false,
        };

        self.alerts.entry(component.to_string()).or_insert_with(Vec::new).push(alert.clone());

        match severity {
            AlertSeverity::Info => info!("Alert created: {}", alert.message),
            AlertSeverity::Warning => warn!("Alert created: {}", alert.message),
            AlertSeverity::Error => error!("Alert created: {}", alert.message),
            AlertSeverity::Critical => error!("CRITICAL ALERT: {}", alert.message),
        }

        alert_id
    }

    /// Resolve an alert
    pub fn resolve_alert(&self, component: &str, alert_id: &str) {
        if let Some(mut alerts) = self.alerts.get_mut(component) {
            if let Some(alert) = alerts.iter_mut().find(|a| a.id == alert_id) {
                alert.resolved = true;
                info!("Alert resolved: {}", alert.message);
            }
        }
    }

    /// Get active alerts
    pub fn get_active_alerts(&self) -> Vec<Alert> {
        self.alerts.iter()
            .flat_map(|entry| entry.value().clone().into_iter().filter(|alert| !alert.resolved))
            .collect()
    }

    /// Get alerts by component
    pub fn get_alerts_by_component(&self, component: &str) -> Vec<Alert> {
        self.alerts.get(component)
            .map(|alerts| {
                alerts.value().iter().filter(|alert| !alert.resolved).cloned().collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_metrics_recorder() {
        let config = ObservabilityConfig::default();
        let recorder = MetricsRecorder::new(config);

        recorder.record_operation("list", "pods", Some("default"));
        recorder.record_error("get", "pods", "NotFound", Some("default"));
        recorder.record_duration("create", "pods", Duration::from_millis(100), Some("default"));
        recorder.record_cache_access("list", true);

        let snapshot = recorder.get_metrics_snapshot();
        assert!(snapshot.contains_key("operation_list_pods"));
        assert!(snapshot.contains_key("error_get_pods_error"));
        assert!(snapshot.contains_key("duration_create_pods_avg_ms"));
    }

    #[tokio::test]
    async fn test_health_checker() {
        let checker = HealthChecker::new();

        checker.update_health("kube_client", HealthStatus::Healthy, None, HashMap::new());
        checker.update_health("cache", HealthStatus::Degraded, Some("High latency".to_string()), HashMap::new());

        let status = checker.get_health_status();
        assert_eq!(status.len(), 2);
        assert!(!checker.is_healthy()); // Because cache is degraded
    }

    #[tokio::test]
    async fn test_alert_manager() {
        let config = ObservabilityConfig::default();
        let manager = AlertManager::new(config);

        let alert_id = manager.create_alert("kube_client", AlertSeverity::Error, "Connection failed".to_string());
        let active_alerts = manager.get_active_alerts();
        assert_eq!(active_alerts.len(), 1);

        manager.resolve_alert("kube_client", &alert_id);
        let active_alerts = manager.get_active_alerts();
        assert_eq!(active_alerts.len(), 0);
    }
}