use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::autoscaling::v1::HorizontalPodAutoscaler;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// HorizontalPodAutoscaler operations with session integration
pub struct HorizontalPodAutoscalerOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HPAScaleSpec {
    pub min_replicas: Option<i32>,
    pub max_replicas: i32,
    pub target_cpu_utilization_percentage: Option<i32>,
}

impl HorizontalPodAutoscalerOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List horizontalpodautoscalers with session tracking
    #[instrument(skip(self), fields(operation = "list_horizontalpodautoscalers"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<HorizontalPodAutoscaler>> {
        let result = self.operations.list_resources::<HorizontalPodAutoscaler>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific horizontalpodautoscaler with session tracking
    #[instrument(skip(self), fields(operation = "get_horizontalpodautoscaler"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<HorizontalPodAutoscaler> {
        let result = self.operations.get_resource::<HorizontalPodAutoscaler>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a horizontalpodautoscaler with session tracking
    #[instrument(skip(self, hpa), fields(operation = "create_horizontalpodautoscaler"))]
    pub async fn create(&self, hpa: &HorizontalPodAutoscaler, namespace: &str, session_id: Option<&str>) -> KubeResult<HorizontalPodAutoscaler> {
        let result = self.operations.create_resource::<HorizontalPodAutoscaler>(hpa, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a horizontalpodautoscaler with session tracking
    #[instrument(skip(self, hpa), fields(operation = "update_horizontalpodautoscaler"))]
    pub async fn update(&self, hpa: &HorizontalPodAutoscaler, namespace: &str, session_id: Option<&str>) -> KubeResult<HorizontalPodAutoscaler> {
        let result = self.operations.update_resource::<HorizontalPodAutoscaler>(hpa, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a horizontalpodautoscaler with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_horizontalpodautoscaler"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<HorizontalPodAutoscaler> {
        let api = Api::<HorizontalPodAutoscaler>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch horizontalpodautoscaler {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a horizontalpodautoscaler with session tracking
    #[instrument(skip(self), fields(operation = "delete_horizontalpodautoscaler"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<HorizontalPodAutoscaler>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Update HPA scaling parameters
    #[instrument(skip(self), fields(operation = "update_hpa_scaling"))]
    pub async fn update_scaling(&self, name: &str, namespace: &str, spec: HPAScaleSpec, session_id: Option<&str>) -> KubeResult<HorizontalPodAutoscaler> {
        let api = Api::<HorizontalPodAutoscaler>::namespaced(self.client.clone(), namespace);

        // Get current HPA
        let mut hpa = api.get(name).await
            .map_err(|e| {
                error!("Failed to get horizontalpodautoscaler {} for scaling update: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update scaling parameters
        if let Some(spec_ref) = hpa.spec.as_mut() {
            spec_ref.min_replicas = spec.min_replicas;
            spec_ref.max_replicas = spec.max_replicas;
            if let Some(target_cpu) = spec.target_cpu_utilization_percentage {
                spec_ref.target_cpu_utilization_percentage = Some(target_cpu);
            }
        }

        // Update the HPA
        let result = api.replace(name, &Default::default(), &hpa).await
            .map_err(|e| {
                error!("Failed to update horizontalpodautoscaler scaling {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_hpa_operation", "update_scaling").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_scaling_update", &format!("{}:{}-{}", name, spec.min_replicas.unwrap_or(0), spec.max_replicas)).await?;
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
impl crate::services::kube::resources::KubeResourceOperations<HorizontalPodAutoscaler> for HorizontalPodAutoscalerOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for horizontalpodautoscaler operations
crate::impl_tauri_commands!(
    HorizontalPodAutoscaler,
    kube_list_horizontalpodautoscalers,
    kube_get_horizontalpodautoscaler,
    kube_create_horizontalpodautoscaler,
    kube_update_horizontalpodautoscaler,
    kube_patch_horizontalpodautoscaler,
    kube_delete_horizontalpodautoscaler,
    "horizontalpodautoscalers"
);

#[tauri::command]
pub async fn kube_update_hpa_scaling(name: String, spec: HPAScaleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::autoscaling::v1::HorizontalPodAutoscaler> {
    tracing::info!("Updating HPA scaling for {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let hpa_ops = HorizontalPodAutoscalerOperations::new(client, operations, session_manager);
    hpa_ops.update_scaling(&name, "default", spec, None).await
}