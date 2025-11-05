use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::apps::v1::ReplicaSet;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// ReplicaSet operations with session integration
pub struct ReplicaSetOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplicaSetScaleSpec {
    pub replicas: i32,
}

impl ReplicaSetOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List replicasets with session tracking
    #[instrument(skip(self), fields(operation = "list_replicasets"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<ReplicaSet>> {
        let result = self.operations.list_resources::<ReplicaSet>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific replicaset with session tracking
    #[instrument(skip(self), fields(operation = "get_replicaset"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<ReplicaSet> {
        let result = self.operations.get_resource::<ReplicaSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a replicaset with session tracking
    #[instrument(skip(self, replicaset), fields(operation = "create_replicaset"))]
    pub async fn create(&self, replicaset: &ReplicaSet, namespace: &str, session_id: Option<&str>) -> KubeResult<ReplicaSet> {
        let result = self.operations.create_resource::<ReplicaSet>(replicaset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a replicaset with session tracking
    #[instrument(skip(self, replicaset), fields(operation = "update_replicaset"))]
    pub async fn update(&self, replicaset: &ReplicaSet, namespace: &str, session_id: Option<&str>) -> KubeResult<ReplicaSet> {
        let result = self.operations.update_resource::<ReplicaSet>(replicaset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a replicaset with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_replicaset"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<ReplicaSet> {
        let api = Api::<ReplicaSet>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch replicaset {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a replicaset with session tracking
    #[instrument(skip(self), fields(operation = "delete_replicaset"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<ReplicaSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Scale a replicaset
    #[instrument(skip(self), fields(operation = "scale_replicaset"))]
    pub async fn scale(&self, name: &str, namespace: &str, spec: ReplicaSetScaleSpec, session_id: Option<&str>) -> KubeResult<ReplicaSet> {
        let api = Api::<ReplicaSet>::namespaced(self.client.clone(), namespace);

        // Get current replicaset
        let mut replicaset = api.get(name).await
            .map_err(|e| {
                error!("Failed to get replicaset {} for scaling: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update replicas
        if let Some(spec_ref) = replicaset.spec.as_mut() {
            spec_ref.replicas = Some(spec.replicas);
        }

        // Update the replicaset
        let result = api.replace(name, &Default::default(), &replicaset).await
            .map_err(|e| {
                error!("Failed to scale replicaset {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_replicaset_operation", "scale").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_scale_target", &format!("{}:{}", name, spec.replicas)).await?;
        }

        Ok(result)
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
impl crate::services::kube::resources::KubeResourceOperations<ReplicaSet> for ReplicaSetOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for replicaset operations
crate::impl_tauri_commands!(
    ReplicaSet,
    kube_list_replicasets,
    kube_get_replicaset,
    kube_create_replicaset,
    kube_update_replicaset,
    kube_patch_replicaset,
    kube_delete_replicaset,
    "replicasets"
);

#[tauri::command]
pub async fn kube_scale_replicaset(name: String, spec: ReplicaSetScaleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::apps::v1::ReplicaSet> {
    tracing::info!("Scaling replicaset {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let replicaset_ops = ReplicaSetOperations::new(client, operations, session_manager);
    replicaset_ops.scale(&name, "default", spec, None).await
}