#![allow(dead_code)]

pub mod aws;
pub mod aws_s3;
pub mod dock_progress;
pub mod http;
pub mod kube;
pub mod kube_config;
pub mod request;
pub mod shell;
pub mod wsdl;

pub mod commands {
    use crate::errors::{APIError, ApiResult};
    pub use crate::services::aws::commands::*;
    pub use crate::services::aws_s3::commands::*;
    pub use crate::services::dock_progress::commands::*;
    pub use crate::services::http::commands::*;
    pub use crate::services::kube::client::*;
    pub use crate::services::kube_config::commands::*;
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
            wsdl_list_services,
            wsdl_list_operations,
            wsdl_generate_soap_request,
            clear_wsdl_cache,
            invalidate_wsdl_cache,
            kube_get_current_context,
            kube_list_contexts,
            kube_get_context_auth_info,
            kube_set_current_kubeconfig,
            kube_list_namespaces,
            kube_list_pods,
            kube_get_pod,
            kube_delete_pod,
            kube_list_deployments,
            kube_restart_deployment,
            kube_restart_statefulset,
            kube_list_services,
            kube_list_jobs,
            kube_list_cronjobs,
            kube_list_configmaps,
            kube_list_secrets,
            kube_list_ingresses,
            kube_list_persistentvolumes,
            kube_list_persistentvolumeclaims,
            kube_replace_pod,
            kube_replace_deployment,
            kube_replace_job,
            kube_replace_cronjob,
            kube_replace_configmap,
            kube_replace_secret,
            kube_replace_service,
            kube_replace_ingress,
            kube_replace_persistentvolumeclaim,
            kube_get_core_api_versions,
            kube_get_core_api_resources,
            kube_get_api_groups,
            kube_get_api_group_resources,
            kube_trigger_cronjob,
            run_kubectl,
            apply_yaml,
            get_clean_yaml
        ]
    }
}
