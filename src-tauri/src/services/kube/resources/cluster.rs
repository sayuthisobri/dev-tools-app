use crate::errors::kube_error::{KubeResult, KubeError};
use crate::errors::kube_error::KubeErrorWrapper;
use k8s_openapi::api::core::v1::{Namespace, Node, Event, ComponentStatus};
use kube::api::{Api, DeleteParams, ListParams, Patch, PatchParams, PostParams, ResourceExt, WatchEvent, WatchParams};
use kube::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};
use tracing::{error, info};
use tauri::Emitter;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NamespaceSpec {
    pub finalizers: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeSpec {
    pub pod_cidr: Option<String>,
    pub pod_cidrs: Option<Vec<String>>,
    pub provider_id: Option<String>,
    pub unschedulable: Option<bool>,
    pub taints: Option<Vec<NodeTaint>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeTaint {
    pub key: String,
    pub value: Option<String>,
    pub effect: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeStatus {
    pub capacity: Option<std::collections::BTreeMap<String, String>>,
    pub allocatable: Option<std::collections::BTreeMap<String, String>>,
    pub conditions: Option<Vec<NodeCondition>>,
    pub addresses: Option<Vec<NodeAddress>>,
    pub node_info: Option<NodeSystemInfo>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeCondition {
    #[serde(rename = "type")]
    pub condition_type: String,
    pub status: String,
    pub last_heartbeat_time: Option<String>,
    pub last_transition_time: Option<String>,
    pub reason: Option<String>,
    pub message: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeAddress {
    #[serde(rename = "type")]
    pub address_type: String,
    pub address: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeSystemInfo {
    pub machine_id: Option<String>,
    pub system_uuid: Option<String>,
    pub boot_id: Option<String>,
    pub kernel_version: Option<String>,
    pub os_image: Option<String>,
    pub container_runtime_version: Option<String>,
    pub kubelet_version: Option<String>,
    pub kube_proxy_version: Option<String>,
    pub operating_system: Option<String>,
    pub architecture: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EventSpec {
    pub message: Option<String>,
    pub reason: Option<String>,
    #[serde(rename = "type")]
    pub event_type: Option<String>,
    pub count: Option<i32>,
    pub first_timestamp: Option<String>,
    pub last_timestamp: Option<String>,
    pub source: Option<EventSource>,
    pub involved_object: Option<ObjectReference>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EventSource {
    pub component: Option<String>,
    pub host: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ObjectReference {
    pub kind: Option<String>,
    pub namespace: Option<String>,
    pub name: Option<String>,
    pub uid: Option<String>,
    pub api_version: Option<String>,
    pub resource_version: Option<String>,
    pub field_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ComponentStatusSpec {
    pub conditions: Option<Vec<ComponentCondition>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ComponentCondition {
    #[serde(rename = "type")]
    pub condition_type: String,
    pub status: String,
    pub message: Option<String>,
    pub error: Option<String>,
}

pub struct Cluster {
    client: Client,
}

impl Cluster {
    pub fn new(client: Client) -> Self {
        Cluster { client }
    }

    // Namespace operations

    /// List all namespaces (cluster-scoped)
    pub async fn list_namespaces(&self) -> KubeResult<Vec<Namespace>> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());
        let lp = ListParams::default();

        namespaces
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list namespaces: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific namespace
    pub async fn get_namespace(&self, name: &str) -> KubeResult<Namespace> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());

        namespaces.get(name).await.map_err(|e| {
            error!("Failed to get namespace {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new namespace
    pub async fn create_namespace(&self, namespace: &Namespace) -> KubeResult<Namespace> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());
        let pp = PostParams::default();

        namespaces.create(&pp, namespace).await.map_err(|e| {
            error!("Failed to create namespace: {}", e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing namespace
    pub async fn update_namespace(&self, namespace: &Namespace) -> KubeResult<Namespace> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());

        namespaces.replace(namespace.name_any().as_str(), &Default::default(), namespace).await.map_err(|e| {
            error!("Failed to update namespace {}: {}", namespace.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a namespace
    pub async fn patch_namespace(&self, name: &str, patch: serde_json::Value) -> KubeResult<Namespace> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        namespaces.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch namespace {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a namespace
    pub async fn delete_namespace(&self, name: &str) -> KubeResult<()> {
        let namespaces: Api<Namespace> = Api::all(self.client.clone());
        let dp = DeleteParams::default();

        namespaces.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete namespace {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // Node operations

    /// List all nodes (cluster-scoped)
    pub async fn list_nodes(&self) -> KubeResult<Vec<Node>> {
        let nodes: Api<Node> = Api::all(self.client.clone());
        let lp = ListParams::default();

        nodes
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list nodes: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific node
    pub async fn get_node(&self, name: &str) -> KubeResult<Node> {
        let nodes: Api<Node> = Api::all(self.client.clone());

        nodes.get(name).await.map_err(|e| {
            error!("Failed to get node {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing node
    pub async fn update_node(&self, node: &Node) -> KubeResult<Node> {
        let nodes: Api<Node> = Api::all(self.client.clone());

        nodes.replace(node.name_any().as_str(), &Default::default(), node).await.map_err(|e| {
            error!("Failed to update node {}: {}", node.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a node
    pub async fn patch_node(&self, name: &str, patch: serde_json::Value) -> KubeResult<Node> {
        let nodes: Api<Node> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        nodes.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch node {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    // Event operations

    /// List all events in a namespace
    pub async fn list_events(&self, namespace: &str) -> KubeResult<Vec<Event>> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        events
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list events in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific event
    pub async fn get_event(&self, namespace: &str, name: &str) -> KubeResult<Event> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);

        events.get(name).await.map_err(|e| {
            error!("Failed to get event {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new event
    pub async fn create_event(&self, namespace: &str, event: &Event) -> KubeResult<Event> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        events.create(&pp, event).await.map_err(|e| {
            error!("Failed to create event in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing event
    pub async fn update_event(&self, namespace: &str, event: &Event) -> KubeResult<Event> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);

        events.replace(event.name_any().as_str(), &Default::default(), event).await.map_err(|e| {
            error!("Failed to update event {}/{}: {}", namespace, event.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch an event
    pub async fn patch_event(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<Event> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        events.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch event {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete an event
    pub async fn delete_event(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        events.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete event {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    /// Stream events from a namespace
    pub async fn stream_events(&self, namespace: &str) -> KubeResult<ReceiverStream<String>> {
        let events: Api<Event> = Api::namespaced(self.client.clone(), namespace);
        let wp = WatchParams::default();

        let watcher = events.watch(&wp, "0").await.map_err(|e| {
            error!("Failed to start event stream for namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        let (tx, rx) = mpsc::channel(100);

        tokio::spawn(async move {
            let mut pinned_stream = Box::pin(watcher);
            while let Some(event) = pinned_stream.next().await {
                match event {
                    Ok(WatchEvent::Added(event) | WatchEvent::Modified(event) | WatchEvent::Deleted(event)) => {
                        if let Ok(json) = serde_json::to_string(&event) {
                            if tx.send(json).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(e) => {
                        error!("Error in event stream: {}", e);
                        break;
                    }
                    _ => {} // Ignore bookmarks
                }
            }
        });

        Ok(ReceiverStream::new(rx))
    }

    // ComponentStatus operations

    /// List all component statuses (cluster-scoped)
    pub async fn list_component_statuses(&self) -> KubeResult<Vec<ComponentStatus>> {
        let component_statuses: Api<ComponentStatus> = Api::all(self.client.clone());
        let lp = ListParams::default();

        component_statuses
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list component statuses: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific component status
    pub async fn get_component_status(&self, name: &str) -> KubeResult<ComponentStatus> {
        let component_statuses: Api<ComponentStatus> = Api::all(self.client.clone());

        component_statuses.get(name).await.map_err(|e| {
            error!("Failed to get component status {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Get health status of cluster components
    pub async fn get_cluster_health(&self) -> KubeResult<Vec<ComponentHealth>> {
        let component_statuses = self.list_component_statuses().await?;

        let mut health_status = Vec::new();

        for status in component_statuses {
            let name = status.name_any();
            let conditions = status.conditions.unwrap_or_default();

            let health = if conditions.is_empty() {
                ComponentHealthStatus::Unknown
            } else {
                let has_healthy = conditions.iter().any(|c| c.type_ == "Healthy" && c.status == "True");
                let has_unhealthy = conditions.iter().any(|c| c.type_ == "Healthy" && c.status == "False");

                if has_healthy {
                    ComponentHealthStatus::Healthy
                } else if has_unhealthy {
                    ComponentHealthStatus::Unhealthy
                } else {
                    ComponentHealthStatus::Unknown
                }
            };

            let converted_conditions: Vec<ComponentCondition> = conditions.into_iter().map(|c| ComponentCondition {
                condition_type: c.type_,
                status: c.status,
                message: c.message,
                error: c.error,
            }).collect();

            health_status.push(ComponentHealth {
                name,
                status: health,
                conditions: converted_conditions,
            });
        }

        Ok(health_status)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ComponentHealth {
    pub name: String,
    pub status: ComponentHealthStatus,
    pub conditions: Vec<ComponentCondition>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ComponentHealthStatus {
    Healthy,
    Unhealthy,
    Unknown,
}

// Tauri commands

// Namespace commands
#[tauri::command]
pub async fn kube_list_namespaces() -> KubeResult<Vec<Namespace>> {
    info!("Listing namespaces");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.list_namespaces().await
}

#[tauri::command]
pub async fn kube_get_namespace(name: String) -> KubeResult<Namespace> {
    info!("Getting namespace {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.get_namespace(&name).await
}

#[tauri::command]
pub async fn kube_create_namespace(namespace: Namespace) -> KubeResult<Namespace> {
    info!("Creating namespace");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.create_namespace(&namespace).await
}

#[tauri::command]
pub async fn kube_update_namespace(namespace: Namespace) -> KubeResult<Namespace> {
    info!("Updating namespace");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.update_namespace(&namespace).await
}

#[tauri::command]
pub async fn kube_patch_namespace(name: String, patch: serde_json::Value) -> KubeResult<Namespace> {
    info!("Patching namespace {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.patch_namespace(&name, patch).await
}

#[tauri::command]
pub async fn kube_delete_namespace(name: String) -> KubeResult<()> {
    info!("Deleting namespace {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.delete_namespace(&name).await
}

// Node commands
#[tauri::command]
pub async fn kube_list_nodes() -> KubeResult<Vec<Node>> {
    info!("Listing nodes");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.list_nodes().await
}

#[tauri::command]
pub async fn kube_get_node(name: String) -> KubeResult<Node> {
    info!("Getting node {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.get_node(&name).await
}

#[tauri::command]
pub async fn kube_update_node(node: Node) -> KubeResult<Node> {
    info!("Updating node");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.update_node(&node).await
}

#[tauri::command]
pub async fn kube_patch_node(name: String, patch: serde_json::Value) -> KubeResult<Node> {
    info!("Patching node {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.patch_node(&name, patch).await
}

// Event commands
#[tauri::command]
pub async fn kube_list_events(namespace: String) -> KubeResult<Vec<Event>> {
    info!("Listing events in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.list_events(&namespace).await
}

#[tauri::command]
pub async fn kube_get_event(namespace: String, name: String) -> KubeResult<Event> {
    info!("Getting event {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.get_event(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_event(namespace: String, event: Event) -> KubeResult<Event> {
    info!("Creating event in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.create_event(&namespace, &event).await
}

#[tauri::command]
pub async fn kube_update_event(namespace: String, event: Event) -> KubeResult<Event> {
    info!("Updating event in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.update_event(&namespace, &event).await
}

#[tauri::command]
pub async fn kube_patch_event(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<Event> {
    info!("Patching event {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.patch_event(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_event(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting event {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.delete_event(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_stream_events(namespace: String, app: tauri::AppHandle) -> KubeResult<()> {
    info!("Starting event stream for namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    let mut event_stream = cluster.stream_events(&namespace).await?;

    tokio::spawn(async move {
        while let Some(event_json) = event_stream.next().await {
            if let Err(e) = app.emit("kube-events", event_json) {
                error!("Failed to emit kube events: {}", e);
                break;
            }
        }
    });

    Ok(())
}

// ComponentStatus commands
#[tauri::command]
pub async fn kube_list_component_statuses() -> KubeResult<Vec<ComponentStatus>> {
    info!("Listing component statuses");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.list_component_statuses().await
}

#[tauri::command]
pub async fn kube_get_component_status(name: String) -> KubeResult<ComponentStatus> {
    info!("Getting component status {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.get_component_status(&name).await
}

#[tauri::command]
pub async fn kube_get_cluster_health() -> KubeResult<Vec<ComponentHealth>> {
    info!("Getting cluster health status");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let cluster = Cluster::new(client);
    cluster.get_cluster_health().await
}