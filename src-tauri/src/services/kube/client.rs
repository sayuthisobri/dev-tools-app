use crate::errors::kube_error::KubeResult;
use crate::services::kube::{KubeOperations, ConnectionConfig, WatchManager, WatchConfig, MetricsRecorder, ObservabilityConfig, TracingUtils, PerformanceProfiler, HealthChecker, AlertManager, SessionManager, RecoveryStrategy, FileSessionStorage, WatcherSnapshot};
use crate::services::kube::observability::HealthStatus;
use k8s_openapi::api::apps::v1::Deployment;
use k8s_openapi::api::core::v1::Pod;
use kube::core::ObjectList;
use log::{debug, trace};
use std::sync::Arc;

pub struct KubeClient {
    pub client: kube::Client,
    operations: KubeOperations,
    watch_manager: WatchManager,
    metrics_recorder: Arc<MetricsRecorder>,
    performance_profiler: PerformanceProfiler,
    health_checker: HealthChecker,
    alert_manager: AlertManager,
}

impl KubeClient {
    pub async fn new(context: Option<String>) -> KubeResult<KubeClient> {
        Self::new_with_session(context, None).await
    }

    pub async fn new_with_session(context: Option<String>, _session_manager: Option<Arc<SessionManager>>) -> KubeResult<KubeClient> {
        let client = get_client(context).await?;

        // Initialize observability components
        let observability_config = ObservabilityConfig::default();
        TracingUtils::init_tracing(&observability_config)?;

        let metrics_recorder = Arc::new(MetricsRecorder::new(observability_config.clone()));
        let performance_profiler = PerformanceProfiler::new(observability_config.clone());
        let health_checker = HealthChecker::new();
        let alert_manager = AlertManager::new(observability_config.clone());

        // Initialize operations with default config
        let connection_config = ConnectionConfig::default();
        let operations = KubeOperations::new(client.clone(), connection_config);

        // Initialize watch manager
        let watch_config = WatchConfig::default();
        let watch_manager = WatchManager::new(client.clone(), watch_config);

        // Update health status
        health_checker.update_health("kube_client", HealthStatus::Healthy, None, std::collections::HashMap::new());

        Ok(KubeClient {
            client,
            operations,
            watch_manager,
            metrics_recorder,
            performance_profiler,
            health_checker,
            alert_manager,
        })
    }

    /// Create a client with session support
    pub async fn with_session(session_id: &str, session_manager: Arc<SessionManager>) -> KubeResult<Self> {
        let session = session_manager.get_session(session_id).await?
            .ok_or_else(|| crate::errors::kube_error::KubeError::SessionNotFound { session_id: session_id.to_string() })?;

        let client = get_client(Some(session.context_name.clone())).await?;

        // Initialize observability components
        let observability_config = ObservabilityConfig::default();
        TracingUtils::init_tracing(&observability_config)?;

        let metrics_recorder = Arc::new(MetricsRecorder::new(observability_config.clone()));
        let performance_profiler = PerformanceProfiler::new(observability_config.clone());
        let health_checker = HealthChecker::new();
        let alert_manager = AlertManager::new(observability_config.clone());

        // Initialize operations with session config
        let operations = KubeOperations::new(client.clone(), session.connection_config);

        // Initialize watch manager with session config
        let watch_manager = WatchManager::new(client.clone(), session.watch_config);

        // Update health status
        health_checker.update_health("kube_client", HealthStatus::Healthy, None, std::collections::HashMap::new());

        Ok(KubeClient {
            client,
            operations,
            watch_manager,
            metrics_recorder,
            performance_profiler,
            health_checker,
            alert_manager,
        })
    }

    async fn get_pods(&self, ns: &str) -> KubeResult<ObjectList<Pod>> {
        let operation_id = format!("get_pods_{}_{}", ns, chrono::Utc::now().timestamp_millis());
        self.performance_profiler.start_operation(operation_id.clone(), "list", "pods", Some(ns));

        let result = self.operations.list_resources::<Pod>(ns, None).await;

        self.performance_profiler.end_operation(operation_id, &self.metrics_recorder);
        result
    }

    async fn get_deployments(&self, ns: &str) -> KubeResult<ObjectList<Deployment>> {
        let operation_id = format!("get_deployments_{}_{}", ns, chrono::Utc::now().timestamp_millis());
        self.performance_profiler.start_operation(operation_id.clone(), "list", "deployments", Some(ns));

        let result = self.operations.list_resources::<Deployment>(ns, None).await;

        self.performance_profiler.end_operation(operation_id, &self.metrics_recorder);
        result
    }

    /// Get operations interface
    pub fn operations(&self) -> &KubeOperations {
        &self.operations
    }

    /// Get watch manager
    pub fn watch_manager(&self) -> &WatchManager {
        &self.watch_manager
    }

    /// Get metrics recorder
    pub fn metrics(&self) -> Arc<MetricsRecorder> {
        Arc::clone(&self.metrics_recorder)
    }

    /// Get health checker
    pub fn health_checker(&self) -> &HealthChecker {
        &self.health_checker
    }

    /// Get alert manager
    pub fn alert_manager(&self) -> &AlertManager {
        &self.alert_manager
    }
}

async fn get_client(context: Option<String>) -> KubeResult<kube::Client> {
    debug!("env KUBECONFIG: {:?}", std::env::var_os("KUBECONFIG"));
    let client_config = match context.as_ref() {
        Some(context) => {
            debug!("Getting kubernetes client [{}]", context);
            kube::Config::from_kubeconfig(&kube::config::KubeConfigOptions {
                context: Some(context.to_owned()),
                ..Default::default()
            })
            .await?
        }
        None => {
            debug!("Getting kubernetes client [default]");
            // kube::Config::infer().await?
            kube::Config::from_kubeconfig(&kube::config::KubeConfigOptions {
                context: None,
                ..Default::default()
            })
            .await?
        }
    };
    trace!("Kubernetes client config: {:?}", client_config);
    Ok(kube::Client::try_from(client_config)?)
}

#[cfg(test)]
mod kube_test {
    use crate::services::kube::KubeClient;
    use crate::utils;
    use k8s_openapi::api::apps::v1::Deployment;
    use kube::{Api, ResourceExt};
    use log::LevelFilter::*;
    use log::*;

    fn init_logger(level: Option<LevelFilter>) {
        utils::test::init_test_logger(level.or(Some(Debug)).expect("no debug log level set"));
    }

    #[tokio::test]
    async fn test_get_client() {
        // Initialize logger for tests
        init_logger(Some(Debug));

        let res = KubeClient::new(Some("cdx-dev2".to_string())).await;
        match res {
            Ok(client) => {
                assert_eq!(
                    client
                        .client
                        .apiserver_version()
                        .await
                        .expect("Failed to get api server version")
                        .major
                        .len(),
                    1
                )
            }
            Err(err) => {
                debug!("err {:?}", err)
            }
        }
    }

    #[tokio::test]
    async fn test_get_pods() {
        init_logger(None);
        let k8s = KubeClient::new(Some(String::from("cdx-dev2")))
            .await
            .unwrap();
        let pods = k8s
            .get_pods(k8s.client.default_namespace())
            .await
            .expect("get_pods failed");

        debug!(
            "pods: {:?}",
            pods.items.iter().map(|p| p.name_any()).collect::<Vec<_>>()
        );
        assert!(!pods.items.is_empty());

        let deployments = k8s
            .get_deployments(k8s.client.default_namespace())
            .await
            .expect("get_deployments failed");

        debug!(
            "deployments: {:?}",
            deployments
                .items
                .iter()
                .map(|p| p.name_any())
                .collect::<Vec<_>>()
        );
        assert!(!deployments.items.is_empty());
    }

    #[tokio::test]
    async fn test_get_scale() {
        init_logger(None);
        let k8s = KubeClient::new(Some(String::from("cdx-dev2")))
            .await
            .unwrap();
        let res: Api<Deployment> =
            Api::namespaced(k8s.client.clone(), k8s.client.default_namespace());
        let scale = res
            .get_scale("cdx-transaction")
            .await
            .expect("get_scale failed");

        print!(
            "{}",
            serde_yaml::to_string(&scale).expect("Failed to serialize")
        );
    }
}