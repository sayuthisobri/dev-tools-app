#![allow(dead_code)]

pub mod aws;
pub mod aws_s3;
pub mod dock_progress;
pub mod http;
pub mod kube;
pub mod kube_config;
pub mod kube_log;
pub mod request;
pub mod shell;
pub mod wsdl;

pub mod commands {
    use crate::errors::{APIError, ApiResult};
    pub use crate::services::aws::commands::*;
    pub use crate::services::aws_s3::commands::*;
    pub use crate::services::dock_progress::commands::*;
    pub use crate::services::http::commands::*;
    pub use crate::services::kube_config::commands::*;
    pub use crate::services::kube::resources::config::*;
    pub use crate::services::kube::resources::cluster::*;
    pub use crate::services::kube::resources::rbac::*;
    pub use crate::services::kube::resources::custom::*;
    pub use crate::services::wsdl::commands::*;
    use std::env;
    use tauri::ipc::Invoke;
    use tauri::{command, generate_handler};

    #[command(async)]
    pub async fn env() -> ApiResult<Vec<String>> {
        log::info!("invoke env");
        let path_var = env::var("PATH").map_err(|e| {
            log::error!("Failed to get PATH environment variable: {}", e);
            APIError::General("Environment variable PATH not found".to_string())
        })?;
        let env_list: Vec<String> = path_var.split(':').map(String::from).collect();
        log::info!("env: {:?}", env_list);
        Ok(env_list)
    }

    pub fn setup_handler() -> fn(Invoke) -> bool {
        generate_handler![
            http_send_request,
            http_generate_soap_request,
            http_get_history,
            http_clear_history,
            http_get_environments,
            http_save_environment,
            http_delete_environment,
            load_kube_config,
            aws_profiles,
            aws_s3_buckets,
            aws_s3_objects,
            set_dock_progress,
            clear_dock,
            test_dock_progress,
            set_dock_badge,
            simulate_panic,
            clear_dock_badge,
            env,
            load_wsdl,
            list_services,
            list_operations,
            generate_soap_request,
            clear_wsdl_cache,
            invalidate_wsdl_cache,
            // ConfigMap commands
            kube_list_configmaps,
            kube_get_configmap,
            kube_create_configmap,
            kube_update_configmap,
            kube_patch_configmap,
            kube_delete_configmap,
            // Secret commands
            kube_list_secrets,
            kube_get_secret,
            kube_create_secret,
            kube_update_secret,
            kube_patch_secret,
            kube_delete_secret,
            // PersistentVolume commands
            kube_list_persistent_volumes,
            kube_get_persistent_volume,
            kube_create_persistent_volume,
            kube_update_persistent_volume,
            kube_patch_persistent_volume,
            kube_delete_persistent_volume,
            // PersistentVolumeClaim commands
            kube_list_persistent_volume_claims,
            kube_get_persistent_volume_claim,
            kube_create_persistent_volume_claim,
            kube_update_persistent_volume_claim,
            kube_patch_persistent_volume_claim,
            kube_delete_persistent_volume_claim,
            // StorageClass commands
            kube_list_storage_classes,
            kube_get_storage_class,
            kube_create_storage_class,
            kube_update_storage_class,
            kube_patch_storage_class,
            kube_delete_storage_class,
            // Namespace commands
            kube_list_namespaces,
            kube_get_namespace,
            kube_create_namespace,
            kube_update_namespace,
            kube_patch_namespace,
            kube_delete_namespace,
            // Node commands
            kube_list_nodes,
            kube_get_node,
            kube_update_node,
            kube_patch_node,
            // Event commands
            kube_list_events,
            kube_get_event,
            kube_create_event,
            kube_update_event,
            kube_patch_event,
            kube_delete_event,
            kube_stream_events,
            // ComponentStatus commands
            kube_list_component_statuses,
            kube_get_component_status,
            kube_get_cluster_health,
            // ServiceAccount commands
            kube_list_service_accounts,
            kube_get_service_account,
            kube_create_service_account,
            kube_update_service_account,
            kube_patch_service_account,
            kube_delete_service_account,
            // Role commands
            kube_list_roles,
            kube_get_role,
            kube_create_role,
            kube_update_role,
            kube_patch_role,
            kube_delete_role,
            // RoleBinding commands
            kube_list_role_bindings,
            kube_get_role_binding,
            kube_create_role_binding,
            kube_update_role_binding,
            kube_patch_role_binding,
            kube_delete_role_binding,
            // ClusterRole commands
            kube_list_cluster_roles,
            kube_get_cluster_role,
            kube_create_cluster_role,
            kube_update_cluster_role,
            kube_patch_cluster_role,
            kube_delete_cluster_role,
            // ClusterRoleBinding commands
            kube_list_cluster_role_bindings,
            kube_get_cluster_role_binding,
            kube_create_cluster_role_binding,
            kube_update_cluster_role_binding,
            kube_patch_cluster_role_binding,
            kube_delete_cluster_role_binding,
            // CustomResourceDefinition commands
            kube_list_custom_resource_definitions,
            kube_get_custom_resource_definition,
            kube_create_custom_resource_definition,
            kube_update_custom_resource_definition,
            kube_patch_custom_resource_definition,
            kube_delete_custom_resource_definition,
            // Custom Resource commands
            kube_list_custom_resources,
            kube_get_custom_resource,
            kube_create_custom_resource,
            kube_update_custom_resource,
            kube_patch_custom_resource,
            kube_delete_custom_resource,
            // Metrics commands
            kube_get_metrics,
            kube_get_cluster_metrics,
        ]
    }
}
