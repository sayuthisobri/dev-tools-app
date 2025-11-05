use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::batch::v1::CronJob;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// CronJob operations with session integration
pub struct CronJobOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CronJobScheduleSpec {
    pub schedule: String,
    pub suspend: Option<bool>,
}

impl CronJobOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List cronjobs with session tracking
    #[instrument(skip(self), fields(operation = "list_cronjobs"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<CronJob>> {
        let result = self.operations.list_resources::<CronJob>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific cronjob with session tracking
    #[instrument(skip(self), fields(operation = "get_cronjob"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<CronJob> {
        let result = self.operations.get_resource::<CronJob>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a cronjob with session tracking
    #[instrument(skip(self, cronjob), fields(operation = "create_cronjob"))]
    pub async fn create(&self, cronjob: &CronJob, namespace: &str, session_id: Option<&str>) -> KubeResult<CronJob> {
        let result = self.operations.create_resource::<CronJob>(cronjob, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a cronjob with session tracking
    #[instrument(skip(self, cronjob), fields(operation = "update_cronjob"))]
    pub async fn update(&self, cronjob: &CronJob, namespace: &str, session_id: Option<&str>) -> KubeResult<CronJob> {
        let result = self.operations.update_resource::<CronJob>(cronjob, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a cronjob with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_cronjob"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<CronJob> {
        let api = Api::<CronJob>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch cronjob {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a cronjob with session tracking
    #[instrument(skip(self), fields(operation = "delete_cronjob"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<CronJob>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Update cronjob schedule
    #[instrument(skip(self), fields(operation = "update_cronjob_schedule"))]
    pub async fn update_schedule(&self, name: &str, namespace: &str, spec: CronJobScheduleSpec, session_id: Option<&str>) -> KubeResult<CronJob> {
        let api = Api::<CronJob>::namespaced(self.client.clone(), namespace);

        // Get current cronjob
        let mut cronjob = api.get(name).await
            .map_err(|e| {
                error!("Failed to get cronjob {} for schedule update: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update schedule and suspend status
        if let Some(spec_ref) = cronjob.spec.as_mut() {
            spec_ref.schedule = spec.schedule.clone();
            if let Some(suspend) = spec.suspend {
                spec_ref.suspend = Some(suspend);
            }
        }

        // Update the cronjob
        let result = api.replace(name, &Default::default(), &cronjob).await
            .map_err(|e| {
                error!("Failed to update cronjob schedule {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_cronjob_operation", "update_schedule").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_schedule_update", &format!("{}:{}", name, spec.schedule)).await?;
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
impl crate::services::kube::resources::KubeResourceOperations<CronJob> for CronJobOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for cronjob operations
crate::impl_tauri_commands!(
    CronJob,
    kube_list_cronjobs,
    kube_get_cronjob,
    kube_create_cronjob,
    kube_update_cronjob,
    kube_patch_cronjob,
    kube_delete_cronjob,
    "cronjobs"
);

#[tauri::command]
pub async fn kube_update_cronjob_schedule(name: String, spec: CronJobScheduleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::batch::v1::CronJob> {
    tracing::info!("Updating cronjob schedule for {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let cronjob_ops = CronJobOperations::new(client, operations, session_manager);
    cronjob_ops.update_schedule(&name, "default", spec, None).await
}