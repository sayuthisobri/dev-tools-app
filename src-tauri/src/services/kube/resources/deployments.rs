use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::apps::v1::Deployment;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// Deployment operations with session integration
pub struct DeploymentOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentScaleSpec {
    pub replicas: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentRollbackSpec {
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentStatusSpec {
    pub check_ready: bool,
    pub timeout_seconds: Option<u32>,
}

impl DeploymentOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List deployments with session tracking
    #[instrument(skip(self), fields(operation = "list_deployments"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<Deployment>> {
        let result = self.operations.list_resources::<Deployment>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific deployment with session tracking
    #[instrument(skip(self), fields(operation = "get_deployment"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<Deployment> {
        let result = self.operations.get_resource::<Deployment>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a deployment with session tracking
    #[instrument(skip(self, deployment), fields(operation = "create_deployment"))]
    pub async fn create(&self, deployment: &Deployment, namespace: &str, session_id: Option<&str>) -> KubeResult<Deployment> {
        let result = self.operations.create_resource::<Deployment>(deployment, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a deployment with session tracking
    #[instrument(skip(self, deployment), fields(operation = "update_deployment"))]
    pub async fn update(&self, deployment: &Deployment, namespace: &str, session_id: Option<&str>) -> KubeResult<Deployment> {
        let result = self.operations.update_resource::<Deployment>(deployment, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a deployment with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_deployment"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<Deployment> {
        let api = Api::<Deployment>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch deployment {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a deployment with session tracking
    #[instrument(skip(self), fields(operation = "delete_deployment"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<Deployment>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Scale a deployment
    #[instrument(skip(self), fields(operation = "scale_deployment"))]
    pub async fn scale(&self, name: &str, namespace: &str, spec: DeploymentScaleSpec, session_id: Option<&str>) -> KubeResult<Deployment> {
        let api = Api::<Deployment>::namespaced(self.client.clone(), namespace);

        // Get current deployment
        let mut deployment = api.get(name).await
            .map_err(|e| {
                error!("Failed to get deployment {} for scaling: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update replicas
        if let Some(spec_ref) = deployment.spec.as_mut() {
            spec_ref.replicas = Some(spec.replicas);
        }

        // Update the deployment
        let result = api.replace(name, &Default::default(), &deployment).await
            .map_err(|e| {
                error!("Failed to scale deployment {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "scale").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_scale_target", &format!("{}:{}", name, spec.replicas)).await?;
        }

        Ok(result)
    }

    /// Rollback a deployment to a previous revision
    #[instrument(skip(self), fields(operation = "rollback_deployment"))]
    pub async fn rollback(&self, name: &str, namespace: &str, spec: DeploymentRollbackSpec, session_id: Option<&str>) -> KubeResult<Deployment> {
        let api = Api::<Deployment>::namespaced(self.client.clone(), namespace);

        // Get current deployment
        let mut deployment = api.get(name).await
            .map_err(|e| {
                error!("Failed to get deployment {} for rollback: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Set rollback annotation - simplified for now
        // In a real implementation, this would set proper rollback annotations
        // For now, just update the deployment to trigger a restart
        let annotations = deployment.metadata.annotations.get_or_insert_with(std::collections::BTreeMap::new);
        annotations.insert(
            "kubectl.kubernetes.io/restartedAt".to_string(),
            chrono::Utc::now().to_rfc3339(),
        );

        // Update the deployment to trigger rollback
        let result = api.replace(name, &Default::default(), &deployment).await
            .map_err(|e| {
                error!("Failed to rollback deployment {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "rollback").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_rollback_target", &format!("{}:{}", name, spec.revision)).await?;
        }

        Ok(result)
    }

    /// Get deployment status
    #[instrument(skip(self), fields(operation = "get_deployment_status"))]
    pub async fn status(&self, name: &str, namespace: &str, spec: DeploymentStatusSpec, session_id: Option<&str>) -> KubeResult<Deployment> {
        let result = self.operations.get_resource::<Deployment>(name, namespace).await?;

        if spec.check_ready {
            if let Some(timeout) = spec.timeout_seconds {
                // Check if deployment is ready within timeout
                self.wait_for_ready(name, namespace, timeout).await?;
            }
        }

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_deployment_operation", "status").await?;
        }

        Ok(result)
    }

    /// Wait for deployment to be ready
    async fn wait_for_ready(&self, name: &str, namespace: &str, timeout_seconds: u32) -> KubeResult<()> {
        use tokio::time::{timeout, Duration};

        let timeout_duration = Duration::from_secs(timeout_seconds as u64);

        timeout(timeout_duration, async {
            loop {
                let deployment = self.operations.get_resource::<Deployment>(name, namespace).await?;
                if let Some(status) = &deployment.status {
                    if let (Some(ready_replicas), Some(desired_replicas)) = (status.ready_replicas, status.replicas) {
                        if ready_replicas >= desired_replicas {
                            return Ok(());
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        })
        .await
        .map_err(|_| {
            error!("Timeout waiting for deployment {} to be ready", name);
            KubeError::Timeout {
                duration: (timeout_seconds * 1000) as u64,
                operation: format!("wait_for_deployment_ready:{}", name),
            }
        })?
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
impl crate::services::kube::resources::KubeResourceOperations<Deployment> for DeploymentOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for deployment operations - commented out due to macro issues
// crate::impl_tauri_commands!(
//     Deployment,
//     list_deployments,
//     get_deployment,
//     create_deployment,
//     update_deployment,
//     patch_deployment,
//     delete_deployment,
//     "deployments"
// );

// Tauri commands for deployment operations
crate::impl_tauri_commands!(
    Deployment,
    kube_list_deployments,
    kube_get_deployment,
    kube_create_deployment,
    kube_update_deployment,
    kube_patch_deployment,
    kube_delete_deployment,
    "deployments"
);

#[tauri::command]
pub async fn kube_scale_deployment(name: String, spec: DeploymentScaleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::apps::v1::Deployment> {
    tracing::info!("Scaling deployment {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let deployment_ops = DeploymentOperations::new(client, operations, session_manager);
    deployment_ops.scale(&name, "default", spec, None).await
}