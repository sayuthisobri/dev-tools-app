// Kubernetes resource modules
use crate::errors::kube_error::KubeErrorWrapper;

pub mod workloads;
pub mod services;
pub mod config;
pub mod cluster;
pub mod rbac;
pub mod custom;

// pub mod pods;
// pub mod deployments;

use crate::errors::kube_error::{KubeResult, KubeError};
use kube::api::{Api, DeleteParams, ListParams, Patch, PatchParams, PostParams, ResourceExt};
use kube_core::NamespaceResourceScope;
use kube::Client;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use tracing::error;

/// Common trait for Kubernetes resource operations
#[async_trait::async_trait]
pub trait KubeResourceOperations<T>
where
    T: ResourceExt + kube::Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
    T::DynamicType: Default,
{
    /// Get the client
    fn client(&self) -> &Client;

    /// Get the namespace
    fn namespace(&self) -> &str;

    /// List all resources
    async fn list(&self) -> KubeResult<Vec<T>> {
        let api = self.create_api();
        let lp = ListParams::default();

        api.list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list {}: {}", std::any::type_name::<T>(), e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific resource
    async fn get(&self, name: &str) -> KubeResult<T> {
        let api = self.create_api();

        api.get(name).await.map_err(|e| {
            error!("Failed to get {} {}: {}", std::any::type_name::<T>(), name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new resource
    async fn create(&self, resource: &T) -> KubeResult<T> {
        let api = self.create_api();
        let pp = PostParams::default();

        api.create(&pp, resource).await.map_err(|e| {
            error!("Failed to create {}: {}", std::any::type_name::<T>(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing resource
    async fn update(&self, resource: &T) -> KubeResult<T> {
        let api = self.create_api();

        api.replace(resource.name_any().as_str(), &Default::default(), resource).await.map_err(|e| {
            error!("Failed to update {} {}: {}", std::any::type_name::<T>(), resource.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a resource
    async fn patch(&self, name: &str, patch: serde_json::Value) -> KubeResult<T> {
        let api = self.create_api();
        let patch_params = PatchParams::default();

        api.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch {} {}: {}", std::any::type_name::<T>(), name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a resource
    async fn delete(&self, name: &str) -> KubeResult<()> {
        let api = self.create_api();
        let dp = DeleteParams::default();

        api.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete {} {}: {}", std::any::type_name::<T>(), name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    /// Create the appropriate API instance
    fn create_api(&self) -> Api<T> {
        Api::namespaced(self.client().clone(), self.namespace())
    }
}

/// Macro to implement common Tauri commands for a resource type
#[macro_export]
macro_rules! impl_tauri_commands {
    ($resource_type:ty, $list_fn:ident, $get_fn:ident, $create_fn:ident, $update_fn:ident, $patch_fn:ident, $delete_fn:ident, $resource_name:expr) => {
        #[tauri::command]
        pub async fn $list_fn() -> crate::errors::kube_error::KubeResult<Vec<$resource_type>> {
            tracing::info!("Listing {}", $resource_name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.list().await
        }

        #[tauri::command]
        pub async fn $get_fn(name: String) -> crate::errors::kube_error::KubeResult<$resource_type> {
            tracing::info!("Getting {} {}", $resource_name, name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.get(&name).await
        }

        #[tauri::command]
        pub async fn $create_fn(resource: $resource_type) -> crate::errors::kube_error::KubeResult<$resource_type> {
            tracing::info!("Creating {}", $resource_name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.create(&resource).await
        }

        #[tauri::command]
        pub async fn $update_fn(resource: $resource_type) -> crate::errors::kube_error::KubeResult<$resource_type> {
            tracing::info!("Updating {}", $resource_name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.update(&resource).await
        }

        #[tauri::command]
        pub async fn $patch_fn(name: String, patch: serde_json::Value) -> crate::errors::kube_error::KubeResult<$resource_type> {
            tracing::info!("Patching {} {}", $resource_name, name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.patch(&name, patch).await
        }

        #[tauri::command]
        pub async fn $delete_fn(name: String) -> crate::errors::kube_error::KubeResult<()> {
            tracing::info!("Deleting {} {}", $resource_name, name);

            let client = kube::Client::try_default().await.map_err(|e| {
                tracing::error!("Failed to create kube client: {}", e);
                crate::errors::kube_error::KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

            let operations = Self::new(client);
            operations.delete(&name).await
        }
    };
}