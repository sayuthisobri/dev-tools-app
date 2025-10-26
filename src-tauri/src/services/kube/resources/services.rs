use crate::errors::kube_error::{KubeResult, KubeError};
use crate::errors::kube_error::KubeErrorWrapper;
use k8s_openapi::api::core::v1::Service;
use k8s_openapi::api::networking::v1::{Ingress, NetworkPolicy};
use kube::api::{Api, DeleteParams, ListParams, Patch, PatchParams, PostParams, ResourceExt};
use kube::Client;
use serde::{Deserialize, Serialize};
use tracing::{error, info};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServiceSpec {
    pub ports: Vec<ServicePort>,
    pub selector: std::collections::BTreeMap<String, String>,
    #[serde(rename = "type")]
    pub service_type: Option<String>,
    #[serde(rename = "clusterIP")]
    pub cluster_ip: Option<String>,
    #[serde(rename = "externalIPs")]
    pub external_ips: Option<Vec<String>>,
    #[serde(rename = "loadBalancerIP")]
    pub load_balancer_ip: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServicePort {
    pub name: Option<String>,
    pub port: i32,
    pub target_port: Option<serde_json::Value>,
    pub protocol: Option<String>,
    #[serde(rename = "nodePort")]
    pub node_port: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngressSpec {
    pub ingress_class_name: Option<String>,
    pub default_backend: Option<IngressBackend>,
    pub rules: Option<Vec<IngressRule>>,
    pub tls: Option<Vec<IngressTLS>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngressBackend {
    pub service: Option<IngressServiceBackend>,
    pub resource: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngressServiceBackend {
    pub name: String,
    pub port: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngressRule {
    pub host: Option<String>,
    pub http: Option<HTTPIngressRuleValue>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HTTPIngressRuleValue {
    pub paths: Vec<HTTPIngressPath>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HTTPIngressPath {
    pub path: Option<String>,
    #[serde(rename = "pathType")]
    pub path_type: String,
    pub backend: IngressBackend,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngressTLS {
    pub hosts: Option<Vec<String>>,
    pub secret_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NetworkPolicySpec {
    pub pod_selector: Option<serde_json::Value>,
    pub policy_types: Option<Vec<String>>,
    pub ingress: Option<Vec<NetworkPolicyIngressRule>>,
    pub egress: Option<Vec<NetworkPolicyEgressRule>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NetworkPolicyIngressRule {
    pub ports: Option<Vec<NetworkPolicyPort>>,
    pub from: Option<Vec<NetworkPolicyPeer>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NetworkPolicyEgressRule {
    pub ports: Option<Vec<NetworkPolicyPort>>,
    pub to: Option<Vec<NetworkPolicyPeer>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NetworkPolicyPort {
    pub protocol: Option<String>,
    pub port: Option<serde_json::Value>,
    #[serde(rename = "endPort")]
    pub end_port: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NetworkPolicyPeer {
    pub pod_selector: Option<serde_json::Value>,
    pub namespace_selector: Option<serde_json::Value>,
    pub ip_block: Option<IPBlock>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IPBlock {
    pub cidr: String,
    pub except: Option<Vec<String>>,
}

pub struct Services {
    client: Client,
}

impl Services {
    pub fn new(client: Client) -> Self {
        Services { client }
    }

    // Service operations

    /// List all services in a namespace
    pub async fn list_services(&self, namespace: &str) -> KubeResult<Vec<Service>> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        services
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list services in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific service
    pub async fn get_service(&self, namespace: &str, name: &str) -> KubeResult<Service> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);

        services.get(name).await.map_err(|e| {
            error!("Failed to get service {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new service
    pub async fn create_service(&self, namespace: &str, service: &Service) -> KubeResult<Service> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        services.create(&pp, service).await.map_err(|e| {
            error!("Failed to create service in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing service
    pub async fn update_service(&self, namespace: &str, service: &Service) -> KubeResult<Service> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);

        services.replace(service.name_any().as_str(), &Default::default(), service).await.map_err(|e| {
            error!("Failed to update service {}/{}: {}", namespace, service.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a service
    pub async fn patch_service(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<Service> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        services.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch service {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a service
    pub async fn delete_service(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let services: Api<Service> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        services.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete service {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // Ingress operations

    /// List all ingresses in a namespace
    pub async fn list_ingresses(&self, namespace: &str) -> KubeResult<Vec<Ingress>> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        ingresses
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list ingresses in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific ingress
    pub async fn get_ingress(&self, namespace: &str, name: &str) -> KubeResult<Ingress> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);

        ingresses.get(name).await.map_err(|e| {
            error!("Failed to get ingress {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new ingress
    pub async fn create_ingress(&self, namespace: &str, ingress: &Ingress) -> KubeResult<Ingress> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        ingresses.create(&pp, ingress).await.map_err(|e| {
            error!("Failed to create ingress in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing ingress
    pub async fn update_ingress(&self, namespace: &str, ingress: &Ingress) -> KubeResult<Ingress> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);

        ingresses.replace(ingress.name_any().as_str(), &Default::default(), ingress).await.map_err(|e| {
            error!("Failed to update ingress {}/{}: {}", namespace, ingress.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch an ingress
    pub async fn patch_ingress(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<Ingress> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        ingresses.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch ingress {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete an ingress
    pub async fn delete_ingress(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let ingresses: Api<Ingress> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        ingresses.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete ingress {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // NetworkPolicy operations

    /// List all network policies in a namespace
    pub async fn list_network_policies(&self, namespace: &str) -> KubeResult<Vec<NetworkPolicy>> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        network_policies
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list network policies in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific network policy
    pub async fn get_network_policy(&self, namespace: &str, name: &str) -> KubeResult<NetworkPolicy> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);

        network_policies.get(name).await.map_err(|e| {
            error!("Failed to get network policy {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new network policy
    pub async fn create_network_policy(&self, namespace: &str, network_policy: &NetworkPolicy) -> KubeResult<NetworkPolicy> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        network_policies.create(&pp, network_policy).await.map_err(|e| {
            error!("Failed to create network policy in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing network policy
    pub async fn update_network_policy(&self, namespace: &str, network_policy: &NetworkPolicy) -> KubeResult<NetworkPolicy> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);

        network_policies.replace(network_policy.name_any().as_str(), &Default::default(), network_policy).await.map_err(|e| {
            error!("Failed to update network policy {}/{}: {}", namespace, network_policy.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a network policy
    pub async fn patch_network_policy(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<NetworkPolicy> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        network_policies.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch network policy {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a network policy
    pub async fn delete_network_policy(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let network_policies: Api<NetworkPolicy> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        network_policies.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete network policy {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }
}

// Tauri commands

// Service commands
#[tauri::command]
pub async fn kube_list_services(namespace: String) -> KubeResult<Vec<Service>> {
    info!("Listing services in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.list_services(&namespace).await
}

#[tauri::command]
pub async fn kube_get_service(namespace: String, name: String) -> KubeResult<Service> {
    info!("Getting service {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.get_service(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_service(namespace: String, service: Service) -> KubeResult<Service> {
    info!("Creating service in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.create_service(&namespace, &service).await
}

#[tauri::command]
pub async fn kube_update_service(namespace: String, service: Service) -> KubeResult<Service> {
    info!("Updating service in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.update_service(&namespace, &service).await
}

#[tauri::command]
pub async fn kube_patch_service(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<Service> {
    info!("Patching service {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.patch_service(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_service(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting service {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.delete_service(&namespace, &name).await
}

// Ingress commands
#[tauri::command]
pub async fn kube_list_ingresses(namespace: String) -> KubeResult<Vec<Ingress>> {
    info!("Listing ingresses in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.list_ingresses(&namespace).await
}

#[tauri::command]
pub async fn kube_get_ingress(namespace: String, name: String) -> KubeResult<Ingress> {
    info!("Getting ingress {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.get_ingress(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_ingress(namespace: String, ingress: Ingress) -> KubeResult<Ingress> {
    info!("Creating ingress in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.create_ingress(&namespace, &ingress).await
}

#[tauri::command]
pub async fn kube_update_ingress(namespace: String, ingress: Ingress) -> KubeResult<Ingress> {
    info!("Updating ingress in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.update_ingress(&namespace, &ingress).await
}

#[tauri::command]
pub async fn kube_patch_ingress(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<Ingress> {
    info!("Patching ingress {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.patch_ingress(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_ingress(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting ingress {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.delete_ingress(&namespace, &name).await
}

// NetworkPolicy commands
#[tauri::command]
pub async fn kube_list_network_policies(namespace: String) -> KubeResult<Vec<NetworkPolicy>> {
    info!("Listing network policies in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.list_network_policies(&namespace).await
}

#[tauri::command]
pub async fn kube_get_network_policy(namespace: String, name: String) -> KubeResult<NetworkPolicy> {
    info!("Getting network policy {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.get_network_policy(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_network_policy(namespace: String, network_policy: NetworkPolicy) -> KubeResult<NetworkPolicy> {
    info!("Creating network policy in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.create_network_policy(&namespace, &network_policy).await
}

#[tauri::command]
pub async fn kube_update_network_policy(namespace: String, network_policy: NetworkPolicy) -> KubeResult<NetworkPolicy> {
    info!("Updating network policy in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.update_network_policy(&namespace, &network_policy).await
}

#[tauri::command]
pub async fn kube_patch_network_policy(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<NetworkPolicy> {
    info!("Patching network policy {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.patch_network_policy(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_network_policy(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting network policy {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let services = Services::new(client);
    services.delete_network_policy(&namespace, &name).await
}