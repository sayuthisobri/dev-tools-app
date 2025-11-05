use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::core::v1::Pod;
use kube::api::{Api, AttachParams, LogParams, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};
use tracing::{debug, error, info, instrument};
use futures_util::AsyncBufReadExt;

/// Pod operations with session integration
pub struct PodOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodScaleSpec {
    pub replicas: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodExecSpec {
    pub command: Vec<String>,
    pub container: Option<String>,
    pub tty: bool,
    pub stdin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodLogSpec {
    pub container: Option<String>,
    pub follow: bool,
    pub tail_lines: Option<i64>,
    pub since_seconds: Option<i64>,
    pub timestamps: bool,
}

impl PodOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List pods with session tracking
    #[instrument(skip(self), fields(operation = "list_pods"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<Pod>> {
        let result = self.operations.list_resources::<Pod>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific pod with session tracking
    #[instrument(skip(self), fields(operation = "get_pod"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<Pod> {
        let result = self.operations.get_resource::<Pod>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a pod with session tracking
    #[instrument(skip(self, pod), fields(operation = "create_pod"))]
    pub async fn create(&self, pod: &Pod, namespace: &str, session_id: Option<&str>) -> KubeResult<Pod> {
        let result = self.operations.create_resource::<Pod>(pod, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a pod with session tracking
    #[instrument(skip(self, pod), fields(operation = "update_pod"))]
    pub async fn update(&self, pod: &Pod, namespace: &str, session_id: Option<&str>) -> KubeResult<Pod> {
        let result = self.operations.update_resource::<Pod>(pod, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a pod with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_pod"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<Pod> {
        let api = Api::<Pod>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch pod {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a pod with session tracking
    #[instrument(skip(self), fields(operation = "delete_pod"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<Pod>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Get pod logs with streaming support
    #[instrument(skip(self), fields(operation = "get_pod_logs"))]
    pub async fn logs(&self, name: &str, namespace: &str, spec: PodLogSpec, session_id: Option<&str>) -> KubeResult<ReceiverStream<String>> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);

        let mut log_params = LogParams {
            follow: spec.follow,
            tail_lines: spec.tail_lines,
            since_seconds: spec.since_seconds,
            timestamps: spec.timestamps,
            ..Default::default()
        };

        if let Some(container) = &spec.container {
            log_params.container = Some(container.clone());
        }

        let log_stream = pods
            .log_stream(name, &log_params)
            .await
            .map_err(|e| {
                error!("Failed to get log stream for pod {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        let (tx, rx) = mpsc::channel(100);

        tokio::spawn(async move {
            let mut lines = log_stream.lines();
            while let Some(line) = lines.next().await {
                match line {
                    Ok(log_line) => {
                        if tx.send(log_line).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        error!("Error reading log line: {}", e);
                        break;
                    }
                }
            }
        });

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "logs").await?;
        }

        Ok(ReceiverStream::new(rx))
    }

    /// Execute command in pod
    #[instrument(skip(self), fields(operation = "exec_in_pod"))]
    pub async fn exec(&self, name: &str, namespace: &str, spec: PodExecSpec, session_id: Option<&str>) -> KubeResult<String> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);

        let mut attach_params = AttachParams::default();
        attach_params.container = spec.container.clone();
        attach_params.tty = spec.tty;
        attach_params.stdin = spec.stdin;

        let _attached = pods
            .exec(name, spec.command, &attach_params)
            .await
            .map_err(|e| {
                error!("Failed to exec in pod {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "exec").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        // For now, return a placeholder - exec output handling needs proper implementation
        Ok("Command executed successfully".to_string())
    }

    /// Scale pod (for deployments/replicasets, but can be used for pod management)
    #[instrument(skip(self), fields(operation = "scale_pod"))]
    pub async fn scale(&self, name: &str, namespace: &str, spec: PodScaleSpec, session_id: Option<&str>) -> KubeResult<()> {
        // Pod scaling is typically done via deployment or replicaset
        // This is a placeholder for future implementation
        tracing::debug!("Pod scaling requested for {} in {}: {} replicas", name, namespace, spec.replicas);

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pod_operation", "scale").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Update session metadata helper
    async fn update_session_metadata(&self, session_id: &str, key: &str, value: &str) -> KubeResult<()> {
        if let Some(mut session) = self.session_manager.get_session(session_id).await? {
            session.metadata.insert(key.to_string(), serde_json::Value::String(value.to_string()));
            self.session_manager.save_session(&session).await?;
        }
        Ok(())
    }
}

// Implement the common resource operations trait
impl crate::services::kube::resources::KubeResourceOperations<Pod> for PodOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for pod operations
crate::impl_tauri_commands!(
    Pod,
    kube_list_pods,
    kube_get_pod,
    kube_create_pod,
    kube_update_pod,
    kube_patch_pod,
    kube_delete_pod,
    "pods"
);

#[tauri::command]
pub async fn kube_get_pod_logs(name: String, spec: PodLogSpec) -> crate::errors::kube_error::KubeResult<String> {
    tracing::info!("Getting logs for pod {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let pod_ops = PodOperations::new(client, operations, session_manager);

    // For Tauri compatibility, collect logs into a string instead of streaming
    let mut log_stream = pod_ops.logs(&name, "default", spec, None).await?;
    let mut logs = String::new();

    while let Some(line) = log_stream.next().await {
        logs.push_str(&line);
        logs.push('\n');
    }

    Ok(logs)
}

#[tauri::command]
pub async fn kube_exec_in_pod(name: String, spec: PodExecSpec) -> crate::errors::kube_error::KubeResult<String> {
    tracing::info!("Executing command in pod {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let pod_ops = PodOperations::new(client, operations, session_manager);
    pod_ops.exec(&name, "default", spec, None).await
}

#[tauri::command]
pub async fn kube_scale_pod(name: String, spec: PodScaleSpec) -> crate::errors::kube_error::KubeResult<()> {
    tracing::info!("Scaling pod {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let pod_ops = PodOperations::new(client, operations, session_manager);
    pod_ops.scale(&name, "default", spec, None).await
}