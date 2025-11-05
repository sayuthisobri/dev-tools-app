use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::apps::v1::StatefulSet;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// StatefulSet operations with session integration
pub struct StatefulSetOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatefulSetScaleSpec {
    pub replicas: i32,
}

impl StatefulSetOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List statefulsets with session tracking
    #[instrument(skip(self), fields(operation = "list_statefulsets"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<StatefulSet>> {
        let result = self.operations.list_resources::<StatefulSet>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific statefulset with session tracking
    #[instrument(skip(self), fields(operation = "get_statefulset"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<StatefulSet> {
        let result = self.operations.get_resource::<StatefulSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a statefulset with session tracking
    #[instrument(skip(self, statefulset), fields(operation = "create_statefulset"))]
    pub async fn create(&self, statefulset: &StatefulSet, namespace: &str, session_id: Option<&str>) -> KubeResult<StatefulSet> {
        let result = self.operations.create_resource::<StatefulSet>(statefulset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a statefulset with session tracking
    #[instrument(skip(self, statefulset), fields(operation = "update_statefulset"))]
    pub async fn update(&self, statefulset: &StatefulSet, namespace: &str, session_id: Option<&str>) -> KubeResult<StatefulSet> {
        let result = self.operations.update_resource::<StatefulSet>(statefulset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a statefulset with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_statefulset"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<StatefulSet> {
        let api = Api::<StatefulSet>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch statefulset {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a statefulset with session tracking
    #[instrument(skip(self), fields(operation = "delete_statefulset"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<StatefulSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Scale a statefulset
    #[instrument(skip(self), fields(operation = "scale_statefulset"))]
    pub async fn scale(&self, name: &str, namespace: &str, spec: StatefulSetScaleSpec, session_id: Option<&str>) -> KubeResult<StatefulSet> {
        let api = Api::<StatefulSet>::namespaced(self.client.clone(), namespace);

        // Get current statefulset
        let mut statefulset = api.get(name).await
            .map_err(|e| {
                error!("Failed to get statefulset {} for scaling: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update replicas
        if let Some(spec_ref) = statefulset.spec.as_mut() {
            spec_ref.replicas = Some(spec.replicas);
        }

        // Update the statefulset
        let result = api.replace(name, &Default::default(), &statefulset).await
            .map_err(|e| {
                error!("Failed to scale statefulset {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_statefulset_operation", "scale").await?;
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
impl crate::services::kube::resources::KubeResourceOperations<StatefulSet> for StatefulSetOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for statefulset operations
crate::impl_tauri_commands!(
    StatefulSet,
    kube_list_statefulsets,
    kube_get_statefulset,
    kube_create_statefulset,
    kube_update_statefulset,
    kube_patch_statefulset,
    kube_delete_statefulset,
    "statefulsets"
);

#[tauri::command]
pub async fn kube_scale_statefulset(name: String, spec: StatefulSetScaleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::apps::v1::StatefulSet> {
    tracing::info!("Scaling statefulset {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let statefulset_ops = StatefulSetOperations::new(client, operations, session_manager);
    statefulset_ops.scale(&name, "default", spec, None).await
}