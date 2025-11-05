use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::batch::v1::Job;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// Job operations with session integration
pub struct JobOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobScaleSpec {
    pub parallelism: i32,
}

impl JobOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List jobs with session tracking
    #[instrument(skip(self), fields(operation = "list_jobs"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<Job>> {
        let result = self.operations.list_resources::<Job>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific job with session tracking
    #[instrument(skip(self), fields(operation = "get_job"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<Job> {
        let result = self.operations.get_resource::<Job>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a job with session tracking
    #[instrument(skip(self, job), fields(operation = "create_job"))]
    pub async fn create(&self, job: &Job, namespace: &str, session_id: Option<&str>) -> KubeResult<Job> {
        let result = self.operations.create_resource::<Job>(job, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a job with session tracking
    #[instrument(skip(self, job), fields(operation = "update_job"))]
    pub async fn update(&self, job: &Job, namespace: &str, session_id: Option<&str>) -> KubeResult<Job> {
        let result = self.operations.update_resource::<Job>(job, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a job with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_job"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<Job> {
        let api = Api::<Job>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch job {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a job with session tracking
    #[instrument(skip(self), fields(operation = "delete_job"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<Job>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Scale a job (adjust parallelism)
    #[instrument(skip(self), fields(operation = "scale_job"))]
    pub async fn scale(&self, name: &str, namespace: &str, spec: JobScaleSpec, session_id: Option<&str>) -> KubeResult<Job> {
        let api = Api::<Job>::namespaced(self.client.clone(), namespace);

        // Get current job
        let mut job = api.get(name).await
            .map_err(|e| {
                error!("Failed to get job {} for scaling: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update parallelism
        if let Some(spec_ref) = job.spec.as_mut() {
            spec_ref.parallelism = Some(spec.parallelism);
        }

        // Update the job
        let result = api.replace(name, &Default::default(), &job).await
            .map_err(|e| {
                error!("Failed to scale job {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_job_operation", "scale").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_scale_target", &format!("{}:{}", name, spec.parallelism)).await?;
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
impl crate::services::kube::resources::KubeResourceOperations<Job> for JobOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for job operations
crate::impl_tauri_commands!(
    Job,
    kube_list_jobs,
    kube_get_job,
    kube_create_job,
    kube_update_job,
    kube_patch_job,
    kube_delete_job,
    "jobs"
);

#[tauri::command]
pub async fn kube_scale_job(name: String, spec: JobScaleSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::batch::v1::Job> {
    tracing::info!("Scaling job {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let job_ops = JobOperations::new(client, operations, session_manager);
    job_ops.scale(&name, "default", spec, None).await
}