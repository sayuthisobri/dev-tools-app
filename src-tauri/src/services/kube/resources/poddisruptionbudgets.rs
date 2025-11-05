use crate::errors::kube_error::{KubeResult, KubeError, KubeErrorWrapper};
use crate::services::kube::operations::KubeOperations;
use crate::services::kube::session::SessionManager;
use k8s_openapi::api::policy::v1::PodDisruptionBudget;
use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;
use kube::api::{Api, Patch, PatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, instrument};

/// PodDisruptionBudget operations with session integration
pub struct PodDisruptionBudgetOperations {
    client: Client,
    operations: KubeOperations,
    session_manager: Arc<SessionManager>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PDBUpdateSpec {
    pub min_available: Option<String>,
    pub max_unavailable: Option<String>,
}

impl PodDisruptionBudgetOperations {
    pub fn new(client: Client, operations: KubeOperations, session_manager: Arc<SessionManager>) -> Self {
        Self {
            client,
            operations,
            session_manager,
        }
    }

    /// List poddisruptionbudgets with session tracking
    #[instrument(skip(self), fields(operation = "list_poddisruptionbudgets"))]
    pub async fn list(&self, namespace: &str, session_id: Option<&str>) -> KubeResult<Vec<PodDisruptionBudget>> {
        let result = self.operations.list_resources::<PodDisruptionBudget>(namespace, None).await?;
        let items = result.items;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "list").await?;
        }

        Ok(items)
    }

    /// Get a specific poddisruptionbudget with session tracking
    #[instrument(skip(self), fields(operation = "get_poddisruptionbudget"))]
    pub async fn get(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<PodDisruptionBudget> {
        let result = self.operations.get_resource::<PodDisruptionBudget>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "get").await?;
            self.update_session_metadata(session_id, "current_namespace", namespace).await?;
        }

        Ok(result)
    }

    /// Create a poddisruptionbudget with session tracking
    #[instrument(skip(self, pdb), fields(operation = "create_poddisruptionbudget"))]
    pub async fn create(&self, pdb: &PodDisruptionBudget, namespace: &str, session_id: Option<&str>) -> KubeResult<PodDisruptionBudget> {
        let result = self.operations.create_resource::<PodDisruptionBudget>(pdb, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "create").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Update a poddisruptionbudget with session tracking
    #[instrument(skip(self, pdb), fields(operation = "update_poddisruptionbudget"))]
    pub async fn update(&self, pdb: &PodDisruptionBudget, namespace: &str, session_id: Option<&str>) -> KubeResult<PodDisruptionBudget> {
        let result = self.operations.update_resource::<PodDisruptionBudget>(pdb, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "update").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Patch a poddisruptionbudget with session tracking
    #[instrument(skip(self, patch), fields(operation = "patch_poddisruptionbudget"))]
    pub async fn patch(&self, name: &str, patch: serde_json::Value, namespace: &str, session_id: Option<&str>) -> KubeResult<PodDisruptionBudget> {
        let api = Api::<PodDisruptionBudget>::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        let result = api.patch(name, &patch_params, &Patch::Merge(patch)).await
            .map_err(|e| {
                error!("Failed to patch poddisruptionbudget {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "patch").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(result)
    }

    /// Delete a poddisruptionbudget with session tracking
    #[instrument(skip(self), fields(operation = "delete_poddisruptionbudget"))]
    pub async fn delete(&self, name: &str, namespace: &str, session_id: Option<&str>) -> KubeResult<()> {
        self.operations.delete_resource::<PodDisruptionBudget>(name, namespace).await?;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "delete").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
        }

        Ok(())
    }

    /// Update PDB disruption parameters
    #[instrument(skip(self), fields(operation = "update_pdb_disruption"))]
    pub async fn update_disruption(&self, name: &str, namespace: &str, spec: PDBUpdateSpec, session_id: Option<&str>) -> KubeResult<PodDisruptionBudget> {
        let api = Api::<PodDisruptionBudget>::namespaced(self.client.clone(), namespace);

        // Get current PDB
        let mut pdb = api.get(name).await
            .map_err(|e| {
                error!("Failed to get poddisruptionbudget {} for disruption update: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Update disruption parameters
        if let Some(spec_ref) = pdb.spec.as_mut() {
            if let Some(min_available) = &spec.min_available {
                spec_ref.min_available = Some(IntOrString::String(min_available.clone()));
            }
            if let Some(max_unavailable) = &spec.max_unavailable {
                spec_ref.max_unavailable = Some(IntOrString::String(max_unavailable.clone()));
            }
        }

        // Update the PDB
        let result = api.replace(name, &Default::default(), &pdb).await
            .map_err(|e| {
                error!("Failed to update poddisruptionbudget disruption {}: {}", name, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache
        self.operations.clear_cache().await;

        if let Some(session_id) = session_id {
            self.update_session_metadata(session_id, "last_pdb_operation", "update_disruption").await?;
            self.update_session_metadata(session_id, "last_operation_time", &chrono::Utc::now().to_rfc3339()).await?;
            self.update_session_metadata(session_id, "last_disruption_update", &format!("{}:{:?}/{:?}", name, spec.min_available, spec.max_unavailable)).await?;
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
impl crate::services::kube::resources::KubeResourceOperations<PodDisruptionBudget> for PodDisruptionBudgetOperations {
    fn client(&self) -> &Client {
        &self.client
    }

    fn namespace(&self) -> &str {
        // This would need to be stored or passed in context
        "default"
    }
}

// Tauri commands for poddisruptionbudget operations
crate::impl_tauri_commands!(
    PodDisruptionBudget,
    kube_list_poddisruptionbudgets,
    kube_get_poddisruptionbudget,
    kube_create_poddisruptionbudget,
    kube_update_poddisruptionbudget,
    kube_patch_poddisruptionbudget,
    kube_delete_poddisruptionbudget,
    "poddisruptionbudgets"
);

#[tauri::command]
pub async fn kube_update_pdb_disruption(name: String, spec: PDBUpdateSpec) -> crate::errors::kube_error::KubeResult<k8s_openapi::api::policy::v1::PodDisruptionBudget> {
    tracing::info!("Updating PDB disruption for {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        tracing::error!("Failed to create kube client: {}", e);
        crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = crate::services::kube::ConnectionConfig::default();
    let operations = KubeOperations::new(client.clone(), config);
    let storage = Box::new(crate::services::kube::session::FileSessionStorage::new(std::path::PathBuf::from("/tmp"), None));
    let session_manager = Arc::new(SessionManager::new(storage, crate::services::kube::session::RecoveryStrategy::Immediate));
    let pdb_ops = PodDisruptionBudgetOperations::new(client, operations, session_manager);
    pdb_ops.update_disruption(&name, "default", spec, None).await
}