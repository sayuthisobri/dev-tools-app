use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::apps::v1::DaemonSet;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// DaemonSet operations with session integration
pub struct DaemonSetOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

impl DaemonSetOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List daemonsets with session tracking
    #[instrument(skip(self), fields(operation = "list_daemonsets"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<DaemonSet>> {
        let result = self.operations.list_resources::<DaemonSet>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific daemonset with session tracking
    #[instrument(skip(self), fields(operation = "get_daemonset"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<DaemonSet> {
        let result = self.operations.get_resource::<DaemonSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a daemonset with session tracking
    #[instrument(skip(self, daemonset), fields(operation = "create_daemonset"))]
    pub async fn create(&self, daemonset: &DaemonSet, namespace: &str, session_id: Option<&str>) -> KubeResult<DaemonSet> {
        let result = self.operations.create_resource::<DaemonSet>(daemonset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a daemonset with session tracking
    #[instrument(skip(self, daemonset), fields(operation = "update_daemonset"))]
    pub async fn update(&self, daemonset: &DaemonSet, namespace: &str, session_id: Option<&str>) -> KubeResult<DaemonSet> {
        let result = self.operations.update_resource::<DaemonSet>(daemonset, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a daemonset with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_daemonset"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<DaemonSet> {
        let api = Api::<DaemonSet>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch daemonset {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a daemonset with session tracking
    #[instrument(skip(self), fields(operation = "delete_daemonset"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<DaemonSet>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_daemonset_operation", "delete").await?;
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
impl crate::services::kube::resources::KubeResourceOperations<DaemonSet> for DaemonSetOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for daemonset operations
crate::impl_tauri_commands!(
    DaemonSet,
    kube_list_daemonsets,
    kube_get_daemonset,
    kube_create_daemonset,
    kube_update_daemonset,
    kube_patch_daemonset,
    kube_delete_daemonset,
    "daemonsets"
);