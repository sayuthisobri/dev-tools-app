use crate::errors::kube_error::{KubeResult, KubeError};
use crate::errors::kube_error::KubeErrorWrapper;
use k8s_openapi::api::core::v1::ServiceAccount;
use k8s_openapi::api::rbac::v1::{Role, RoleBinding, ClusterRole, ClusterRoleBinding};
use kube::api::{Api, DeleteParams, ListParams, Patch, PatchParams, PostParams, ResourceExt};
use kube::Client;
use serde::{Deserialize, Serialize};
use tracing::{error, info};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServiceAccountSpec {
    pub automount_service_account_token: Option<bool>,
    pub image_pull_secrets: Option<Vec<LocalObjectReference>>,
    pub secrets: Option<Vec<ObjectReference>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LocalObjectReference {
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ObjectReference {
    pub api_version: Option<String>,
    pub field_path: Option<String>,
    pub kind: Option<String>,
    pub name: Option<String>,
    pub namespace: Option<String>,
    pub resource_version: Option<String>,
    pub uid: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RoleSpec {
    pub rules: Vec<PolicyRule>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PolicyRule {
    pub api_groups: Vec<String>,
    pub resources: Vec<String>,
    pub verbs: Vec<String>,
    pub resource_names: Option<Vec<String>>,
    pub non_resource_urls: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RoleBindingSpec {
    pub subjects: Vec<Subject>,
    pub role_ref: RoleRef,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Subject {
    pub kind: String,
    pub name: String,
    pub namespace: Option<String>,
    pub api_group: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RoleRef {
    pub api_group: String,
    pub kind: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ClusterRoleSpec {
    pub rules: Vec<PolicyRule>,
    pub aggregation_rule: Option<AggregationRule>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AggregationRule {
    pub cluster_role_selectors: Vec<LabelSelector>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LabelSelector {
    pub match_labels: Option<std::collections::BTreeMap<String, String>>,
    pub match_expressions: Option<Vec<LabelSelectorRequirement>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LabelSelectorRequirement {
    pub key: String,
    pub operator: String,
    pub values: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ClusterRoleBindingSpec {
    pub subjects: Vec<Subject>,
    pub role_ref: RoleRef,
}

pub struct Rbac {
    client: Client,
}

impl Rbac {
    pub fn new(client: Client) -> Self {
        Rbac { client }
    }

    // ServiceAccount operations

    /// List all ServiceAccounts in a namespace
    pub async fn list_service_accounts(&self, namespace: &str) -> KubeResult<Vec<ServiceAccount>> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        service_accounts
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list ServiceAccounts in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific ServiceAccount
    pub async fn get_service_account(&self, namespace: &str, name: &str) -> KubeResult<ServiceAccount> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);

        service_accounts.get(name).await.map_err(|e| {
            error!("Failed to get ServiceAccount {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new ServiceAccount
    pub async fn create_service_account(&self, namespace: &str, service_account: &ServiceAccount) -> KubeResult<ServiceAccount> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        service_accounts.create(&pp, service_account).await.map_err(|e| {
            error!("Failed to create ServiceAccount in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing ServiceAccount
    pub async fn update_service_account(&self, namespace: &str, service_account: &ServiceAccount) -> KubeResult<ServiceAccount> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);

        service_accounts.replace(service_account.name_any().as_str(), &Default::default(), service_account).await.map_err(|e| {
            error!("Failed to update ServiceAccount {}/{}: {}", namespace, service_account.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a ServiceAccount
    pub async fn patch_service_account(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<ServiceAccount> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        service_accounts.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch ServiceAccount {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a ServiceAccount
    pub async fn delete_service_account(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let service_accounts: Api<ServiceAccount> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        service_accounts.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete ServiceAccount {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // Role operations

    /// List all Roles in a namespace
    pub async fn list_roles(&self, namespace: &str) -> KubeResult<Vec<Role>> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        roles
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list Roles in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific Role
    pub async fn get_role(&self, namespace: &str, name: &str) -> KubeResult<Role> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);

        roles.get(name).await.map_err(|e| {
            error!("Failed to get Role {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new Role
    pub async fn create_role(&self, namespace: &str, role: &Role) -> KubeResult<Role> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        roles.create(&pp, role).await.map_err(|e| {
            error!("Failed to create Role in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing Role
    pub async fn update_role(&self, namespace: &str, role: &Role) -> KubeResult<Role> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);

        roles.replace(role.name_any().as_str(), &Default::default(), role).await.map_err(|e| {
            error!("Failed to update Role {}/{}: {}", namespace, role.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a Role
    pub async fn patch_role(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<Role> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        roles.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch Role {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a Role
    pub async fn delete_role(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let roles: Api<Role> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        roles.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete Role {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // RoleBinding operations

    /// List all RoleBindings in a namespace
    pub async fn list_role_bindings(&self, namespace: &str) -> KubeResult<Vec<RoleBinding>> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        role_bindings
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list RoleBindings in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific RoleBinding
    pub async fn get_role_binding(&self, namespace: &str, name: &str) -> KubeResult<RoleBinding> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);

        role_bindings.get(name).await.map_err(|e| {
            error!("Failed to get RoleBinding {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new RoleBinding
    pub async fn create_role_binding(&self, namespace: &str, role_binding: &RoleBinding) -> KubeResult<RoleBinding> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        role_bindings.create(&pp, role_binding).await.map_err(|e| {
            error!("Failed to create RoleBinding in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing RoleBinding
    pub async fn update_role_binding(&self, namespace: &str, role_binding: &RoleBinding) -> KubeResult<RoleBinding> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);

        role_bindings.replace(role_binding.name_any().as_str(), &Default::default(), role_binding).await.map_err(|e| {
            error!("Failed to update RoleBinding {}/{}: {}", namespace, role_binding.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a RoleBinding
    pub async fn patch_role_binding(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<RoleBinding> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        role_bindings.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch RoleBinding {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a RoleBinding
    pub async fn delete_role_binding(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let role_bindings: Api<RoleBinding> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        role_bindings.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete RoleBinding {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // ClusterRole operations

    /// List all ClusterRoles (cluster-scoped)
    pub async fn list_cluster_roles(&self) -> KubeResult<Vec<ClusterRole>> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());
        let lp = ListParams::default();

        cluster_roles
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list ClusterRoles: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific ClusterRole
    pub async fn get_cluster_role(&self, name: &str) -> KubeResult<ClusterRole> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());

        cluster_roles.get(name).await.map_err(|e| {
            error!("Failed to get ClusterRole {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new ClusterRole
    pub async fn create_cluster_role(&self, cluster_role: &ClusterRole) -> KubeResult<ClusterRole> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());
        let pp = PostParams::default();

        cluster_roles.create(&pp, cluster_role).await.map_err(|e| {
            error!("Failed to create ClusterRole: {}", e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing ClusterRole
    pub async fn update_cluster_role(&self, cluster_role: &ClusterRole) -> KubeResult<ClusterRole> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());

        cluster_roles.replace(cluster_role.name_any().as_str(), &Default::default(), cluster_role).await.map_err(|e| {
            error!("Failed to update ClusterRole {}: {}", cluster_role.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a ClusterRole
    pub async fn patch_cluster_role(&self, name: &str, patch: serde_json::Value) -> KubeResult<ClusterRole> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        cluster_roles.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch ClusterRole {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a ClusterRole
    pub async fn delete_cluster_role(&self, name: &str) -> KubeResult<()> {
        let cluster_roles: Api<ClusterRole> = Api::all(self.client.clone());
        let dp = DeleteParams::default();

        cluster_roles.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete ClusterRole {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // ClusterRoleBinding operations

    /// List all ClusterRoleBindings (cluster-scoped)
    pub async fn list_cluster_role_bindings(&self) -> KubeResult<Vec<ClusterRoleBinding>> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());
        let lp = ListParams::default();

        cluster_role_bindings
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list ClusterRoleBindings: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific ClusterRoleBinding
    pub async fn get_cluster_role_binding(&self, name: &str) -> KubeResult<ClusterRoleBinding> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());

        cluster_role_bindings.get(name).await.map_err(|e| {
            error!("Failed to get ClusterRoleBinding {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new ClusterRoleBinding
    pub async fn create_cluster_role_binding(&self, cluster_role_binding: &ClusterRoleBinding) -> KubeResult<ClusterRoleBinding> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());
        let pp = PostParams::default();

        cluster_role_bindings.create(&pp, cluster_role_binding).await.map_err(|e| {
            error!("Failed to create ClusterRoleBinding: {}", e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing ClusterRoleBinding
    pub async fn update_cluster_role_binding(&self, cluster_role_binding: &ClusterRoleBinding) -> KubeResult<ClusterRoleBinding> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());

        cluster_role_bindings.replace(cluster_role_binding.name_any().as_str(), &Default::default(), cluster_role_binding).await.map_err(|e| {
            error!("Failed to update ClusterRoleBinding {}: {}", cluster_role_binding.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a ClusterRoleBinding
    pub async fn patch_cluster_role_binding(&self, name: &str, patch: serde_json::Value) -> KubeResult<ClusterRoleBinding> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        cluster_role_bindings.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch ClusterRoleBinding {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a ClusterRoleBinding
    pub async fn delete_cluster_role_binding(&self, name: &str) -> KubeResult<()> {
        let cluster_role_bindings: Api<ClusterRoleBinding> = Api::all(self.client.clone());
        let dp = DeleteParams::default();

        cluster_role_bindings.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete ClusterRoleBinding {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }
}

// Tauri commands

// ServiceAccount commands
#[tauri::command]
pub async fn kube_list_service_accounts(namespace: String) -> KubeResult<Vec<ServiceAccount>> {
    info!("Listing ServiceAccounts in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.list_service_accounts(&namespace).await
}

#[tauri::command]
pub async fn kube_get_service_account(namespace: String, name: String) -> KubeResult<ServiceAccount> {
    info!("Getting ServiceAccount {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.get_service_account(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_service_account(namespace: String, service_account: ServiceAccount) -> KubeResult<ServiceAccount> {
    info!("Creating ServiceAccount in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.create_service_account(&namespace, &service_account).await
}

#[tauri::command]
pub async fn kube_update_service_account(namespace: String, service_account: ServiceAccount) -> KubeResult<ServiceAccount> {
    info!("Updating ServiceAccount in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.update_service_account(&namespace, &service_account).await
}

#[tauri::command]
pub async fn kube_patch_service_account(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<ServiceAccount> {
    info!("Patching ServiceAccount {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.patch_service_account(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_service_account(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting ServiceAccount {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.delete_service_account(&namespace, &name).await
}

// Role commands
#[tauri::command]
pub async fn kube_list_roles(namespace: String) -> KubeResult<Vec<Role>> {
    info!("Listing Roles in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.list_roles(&namespace).await
}

#[tauri::command]
pub async fn kube_get_role(namespace: String, name: String) -> KubeResult<Role> {
    info!("Getting Role {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.get_role(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_role(namespace: String, role: Role) -> KubeResult<Role> {
    info!("Creating Role in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.create_role(&namespace, &role).await
}

#[tauri::command]
pub async fn kube_update_role(namespace: String, role: Role) -> KubeResult<Role> {
    info!("Updating Role in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.update_role(&namespace, &role).await
}

#[tauri::command]
pub async fn kube_patch_role(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<Role> {
    info!("Patching Role {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.patch_role(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_role(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting Role {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.delete_role(&namespace, &name).await
}

// RoleBinding commands
#[tauri::command]
pub async fn kube_list_role_bindings(namespace: String) -> KubeResult<Vec<RoleBinding>> {
    info!("Listing RoleBindings in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.list_role_bindings(&namespace).await
}

#[tauri::command]
pub async fn kube_get_role_binding(namespace: String, name: String) -> KubeResult<RoleBinding> {
    info!("Getting RoleBinding {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.get_role_binding(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_role_binding(namespace: String, role_binding: RoleBinding) -> KubeResult<RoleBinding> {
    info!("Creating RoleBinding in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.create_role_binding(&namespace, &role_binding).await
}

#[tauri::command]
pub async fn kube_update_role_binding(namespace: String, role_binding: RoleBinding) -> KubeResult<RoleBinding> {
    info!("Updating RoleBinding in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.update_role_binding(&namespace, &role_binding).await
}

#[tauri::command]
pub async fn kube_patch_role_binding(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<RoleBinding> {
    info!("Patching RoleBinding {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.patch_role_binding(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_role_binding(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting RoleBinding {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.delete_role_binding(&namespace, &name).await
}

// ClusterRole commands
#[tauri::command]
pub async fn kube_list_cluster_roles() -> KubeResult<Vec<ClusterRole>> {
    info!("Listing ClusterRoles");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.list_cluster_roles().await
}

#[tauri::command]
pub async fn kube_get_cluster_role(name: String) -> KubeResult<ClusterRole> {
    info!("Getting ClusterRole {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.get_cluster_role(&name).await
}

#[tauri::command]
pub async fn kube_create_cluster_role(cluster_role: ClusterRole) -> KubeResult<ClusterRole> {
    info!("Creating ClusterRole");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.create_cluster_role(&cluster_role).await
}

#[tauri::command]
pub async fn kube_update_cluster_role(cluster_role: ClusterRole) -> KubeResult<ClusterRole> {
    info!("Updating ClusterRole");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.update_cluster_role(&cluster_role).await
}

#[tauri::command]
pub async fn kube_patch_cluster_role(name: String, patch: serde_json::Value) -> KubeResult<ClusterRole> {
    info!("Patching ClusterRole {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.patch_cluster_role(&name, patch).await
}

#[tauri::command]
pub async fn kube_delete_cluster_role(name: String) -> KubeResult<()> {
    info!("Deleting ClusterRole {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.delete_cluster_role(&name).await
}

// ClusterRoleBinding commands
#[tauri::command]
pub async fn kube_list_cluster_role_bindings() -> KubeResult<Vec<ClusterRoleBinding>> {
    info!("Listing ClusterRoleBindings");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.list_cluster_role_bindings().await
}

#[tauri::command]
pub async fn kube_get_cluster_role_binding(name: String) -> KubeResult<ClusterRoleBinding> {
    info!("Getting ClusterRoleBinding {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.get_cluster_role_binding(&name).await
}

#[tauri::command]
pub async fn kube_create_cluster_role_binding(cluster_role_binding: ClusterRoleBinding) -> KubeResult<ClusterRoleBinding> {
    info!("Creating ClusterRoleBinding");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.create_cluster_role_binding(&cluster_role_binding).await
}

#[tauri::command]
pub async fn kube_update_cluster_role_binding(cluster_role_binding: ClusterRoleBinding) -> KubeResult<ClusterRoleBinding> {
    info!("Updating ClusterRoleBinding");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.update_cluster_role_binding(&cluster_role_binding).await
}

#[tauri::command]
pub async fn kube_patch_cluster_role_binding(name: String, patch: serde_json::Value) -> KubeResult<ClusterRoleBinding> {
    info!("Patching ClusterRoleBinding {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.patch_cluster_role_binding(&name, patch).await
}

#[tauri::command]
pub async fn kube_delete_cluster_role_binding(name: String) -> KubeResult<()> {
    info!("Deleting ClusterRoleBinding {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let rbac = Rbac::new(client);
    rbac.delete_cluster_role_binding(&name).await
}