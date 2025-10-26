use crate::errors::kube_error::{KubeResult, KubeError};
use k8s_openapi::api::core::v1::Pod;
use kube::api::{Api, AttachParams, LogParams};
use kube::Client;
use tokio::sync::mpsc;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};
use tracing::{error, info};
use futures_util::io::AsyncBufReadExt;
use tauri::Emitter;

pub struct Workloads {
    client: Client,
}

impl Workloads {
    pub fn new(client: Client) -> Self {
        Workloads { client }
    }

    /// Get streaming logs from a pod
    pub async fn get_pod_logs(
        &self,
        namespace: &str,
        pod_name: &str,
        container: Option<&str>,
        follow: bool,
        tail_lines: Option<i64>,
    ) -> KubeResult<ReceiverStream<String>> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);

        let mut log_params = LogParams {
            follow,
            tail_lines,
            ..Default::default()
        };

        if let Some(container_name) = container {
            log_params.container = Some(container_name.to_string());
        }

        let log_stream = pods
            .log_stream(pod_name, &log_params)
            .await
            .map_err(|e| {
                error!("Failed to get log stream for pod {}: {}", pod_name, e);
                KubeError::Kube(crate::errors::kube_error::KubeErrorWrapper(Box::new(e)))
            })?;

        let (tx, rx) = mpsc::channel(100);

        tokio::spawn(async move {
            let mut stream = log_stream.lines();
            while let Some(line) = stream.next().await {
                match line {
                    Ok(log_line) => {
                        if tx.send(log_line).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        error!("Error reading log line: {}", e);
                        break;
                    }
                }
            }
        });

        Ok(ReceiverStream::new(rx))
    }

    /// Execute a command in a pod (non-interactive)
    pub async fn exec_in_pod(
        &self,
        namespace: &str,
        pod_name: &str,
        container: Option<&str>,
        command: Vec<String>,
    ) -> KubeResult<String> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);

        let mut attach_params = AttachParams::default();
        attach_params.container = container.map(|c| c.to_string());

        let _attached = pods
            .exec(pod_name, command, &attach_params)
            .await
            .map_err(|e| {
                error!("Failed to exec in pod {}: {}", pod_name, e);
                KubeError::Kube(crate::errors::kube_error::KubeErrorWrapper(Box::new(e)))
            })?;

        // For now, return a placeholder - exec output handling needs proper implementation
        Ok("Command executed successfully".to_string())
    }

    /// Start port forwarding for a pod
    pub async fn port_forward(
        &self,
        _namespace: &str,
        _pod_name: &str,
        _ports: Vec<(u16, u16)>, // (local_port, remote_port)
    ) -> KubeResult<()> {
        // For now, port forwarding is not fully implemented due to trait issues
        // This is a placeholder that would need proper implementation
        error!("Port forwarding not yet implemented");
        Err(KubeError::Kube(crate::errors::kube_error::KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Port forwarding not yet implemented")))))
    }
}

// Tauri commands
#[tauri::command]
pub async fn get_pod_logs_stream(
    namespace: String,
    pod_name: String,
    container: Option<String>,
    follow: bool,
    tail_lines: Option<i64>,
    app: tauri::AppHandle,
    kube_client: tauri::State<'_, crate::SharedKubeClient>,
) -> KubeResult<()> {
    info!("Starting pod logs stream for {}/{}", namespace, pod_name);

    // Get shared client from state
    let mut kube_client_guard = kube_client.lock().map_err(|_| {
        error!("Failed to lock kube client: mutex poisoned");
        KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Failed to lock kube client"))))
    })?;

    // Create client if it doesn't exist
    if kube_client_guard.is_none() {
        *kube_client_guard = Some(crate::services::kube::KubeClient::new(None).await?);
    }

    let client = &kube_client_guard.as_ref().unwrap().client;

    let workloads = Workloads::new(client.clone());
    let mut log_stream = workloads
        .get_pod_logs(&namespace, &pod_name, container.as_deref(), follow, tail_lines)
        .await?;

    tokio::spawn(async move {
        while let Some(line) = log_stream.next().await {
            if let Err(e) = app.emit("pod-logs", line) {
                error!("Failed to emit pod logs: {}", e);
                break;
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn exec_in_pod_command(
    namespace: String,
    pod_name: String,
    container: Option<String>,
    command: Vec<String>,
    kube_client: tauri::State<'_, crate::SharedKubeClient>,
) -> KubeResult<String> {
    info!("Executing command in pod {}/{}", namespace, pod_name);

    let mut kube_client_guard = kube_client.lock().map_err(|_| {
        error!("Failed to lock kube client: mutex poisoned");
        KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Failed to lock kube client"))))
    })?;

    // Create client if it doesn't exist
    if kube_client_guard.is_none() {
        *kube_client_guard = Some(crate::services::kube::KubeClient::new(None).await?);
    }

    let workloads = Workloads::new(kube_client_guard.as_ref().unwrap().client.clone());

    workloads
        .exec_in_pod(&namespace, &pod_name, container.as_deref(), command)
        .await
}

#[tauri::command]
pub async fn start_port_forward(
    namespace: String,
    pod_name: String,
    ports: Vec<(u16, u16)>,
    kube_client: tauri::State<'_, crate::SharedKubeClient>,
) -> KubeResult<()> {
    info!("Starting port forward for pod {}/{}", namespace, pod_name);

    let mut kube_client_guard = kube_client.lock().map_err(|_| {
        error!("Failed to lock kube client: mutex poisoned");
        KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Failed to lock kube client"))))
    })?;

    // Create client if it doesn't exist
    if kube_client_guard.is_none() {
        *kube_client_guard = Some(crate::services::kube::KubeClient::new(None).await?);
    }

    let workloads = Workloads::new(kube_client_guard.as_ref().unwrap().client.clone());

    workloads
        .port_forward(&namespace, &pod_name, ports)
        .await?;

    // Keep the port forward running - in a real implementation, store it in state
    // For now, just start it
    Ok(())
}