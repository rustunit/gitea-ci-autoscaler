use std::env;
use thiserror::Error;

use crate::hetzner::Placement;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingEnvVar(String),
    #[error("invalid value for {0}: {1}")]
    InvalidValue(String, String),
}

#[derive(Debug, Clone)]
pub struct Config {
    pub poll_interval_secs: u64,
    pub max_nodes: usize,
    pub idle_timeout_mins: u64,
    pub billing_window_mins: u64,
    pub provisioning_timeout_secs: u64,
    /// At most this many servers are created per `scale_up_batch_interval_secs`:
    /// nodes joining all at once spike the k3s master's memory.
    pub scale_up_batch_size: usize,
    pub scale_up_batch_interval_secs: u64,
    /// Server types in order of preference; later ones are fallbacks.
    pub hetzner_server_types: Vec<String>,
    /// Locations in order of preference, tried for each server type in turn.
    pub hetzner_locations: Vec<String>,
    /// How long a placement Hetzner reported as unavailable is skipped.
    pub placement_cooldown_secs: u64,
    pub hetzner_image: String,
    pub hetzner_api_token: String,
    pub cluster_secret: String,
    pub gitea_api_url: String,
    pub gitea_admin_token: String,
    pub pushgateway_url: String,
    pub runner_namespace: String,
    /// Extra args appended to the `k3s agent` command (labels, taints, ...).
    pub k3s_agent_args: String,
}

const DEFAULT_K3S_AGENT_ARGS: &str =
    "--node-label=managed-by=gitea-ci-autoscaler --node-label=node-role=ci-runner";

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            poll_interval_secs: parse_env_or("POLL_INTERVAL_SECS", 5)?,
            max_nodes: parse_env_or("MAX_NODES", 5)?,
            idle_timeout_mins: parse_env_or("IDLE_TIMEOUT_MINS", 5)?,
            billing_window_mins: parse_env_or("BILLING_WINDOW_MINS", 5)?,
            provisioning_timeout_secs: parse_env_or("PROVISIONING_TIMEOUT_SECS", 600)?,
            scale_up_batch_size: positive_env_or("SCALE_UP_BATCH_SIZE", 2)?,
            scale_up_batch_interval_secs: parse_env_or("SCALE_UP_BATCH_INTERVAL_SECS", 15)?,
            hetzner_server_types: list_env_or("HETZNER_SERVER_TYPE", "ccx33")?,
            hetzner_locations: list_env_or("HETZNER_LOCATION", "nbg1")?,
            placement_cooldown_secs: parse_env_or("PLACEMENT_COOLDOWN_SECS", 300)?,
            hetzner_image: env_or("HETZNER_IMAGE", "ubuntu-24.04"),
            hetzner_api_token: required_env("HETZNER_API_TOKEN")?,
            cluster_secret: required_env("CLUSTER_SECRET")?,
            gitea_api_url: required_env("GITEA_API_URL")?,
            gitea_admin_token: required_env("GITEA_ADMIN_TOKEN")?,
            pushgateway_url: required_env("PUSHGATEWAY_URL")?,
            runner_namespace: env_or("RUNNER_NAMESPACE", "gitea-runners"),
            k3s_agent_args: env_or("K3S_AGENT_ARGS", DEFAULT_K3S_AGENT_ARGS),
        })
    }

    /// Every server type in every location, the preferred type first.
    pub fn placements(&self) -> Vec<Placement> {
        self.hetzner_server_types
            .iter()
            .flat_map(|server_type| {
                self.hetzner_locations
                    .iter()
                    .map(move |location| Placement {
                        server_type: server_type.clone(),
                        location: location.clone(),
                    })
            })
            .collect()
    }
}

fn required_env(key: &str) -> Result<String, ConfigError> {
    env::var(key).map_err(|_| ConfigError::MissingEnvVar(key.to_string()))
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

/// Comma-separated list; a single value is a list of one.
fn list_env_or(key: &str, default: &str) -> Result<Vec<String>, ConfigError> {
    let raw = env_or(key, default);
    let items: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if items.is_empty() {
        return Err(ConfigError::InvalidValue(key.to_string(), raw));
    }
    Ok(items)
}

fn parse_env_or<T: std::str::FromStr>(key: &str, default: T) -> Result<T, ConfigError> {
    match env::var(key) {
        Ok(val) => val
            .parse()
            .map_err(|_| ConfigError::InvalidValue(key.to_string(), val)),
        Err(_) => Ok(default),
    }
}

/// Like `parse_env_or`, but rejects 0.
fn positive_env_or(key: &str, default: usize) -> Result<usize, ConfigError> {
    match parse_env_or(key, default)? {
        0 => Err(ConfigError::InvalidValue(key.to_string(), "0".to_string())),
        n => Ok(n),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Serialize env-mutating tests
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn clear_env() {
        for key in [
            "POLL_INTERVAL_SECS",
            "MAX_NODES",
            "IDLE_TIMEOUT_MINS",
            "BILLING_WINDOW_MINS",
            "PROVISIONING_TIMEOUT_SECS",
            "SCALE_UP_BATCH_SIZE",
            "SCALE_UP_BATCH_INTERVAL_SECS",
            "HETZNER_SERVER_TYPE",
            "HETZNER_LOCATION",
            "PLACEMENT_COOLDOWN_SECS",
            "HETZNER_IMAGE",
            "HETZNER_API_TOKEN",
            "CLUSTER_SECRET",
            "GITEA_API_URL",
            "GITEA_ADMIN_TOKEN",
            "PUSHGATEWAY_URL",
            "RUNNER_NAMESPACE",
            "K3S_AGENT_ARGS",
        ] {
            unsafe { env::remove_var(key) };
        }
    }

    fn set_required_env() {
        unsafe {
            env::set_var("HETZNER_API_TOKEN", "hetzner-token");
            env::set_var("CLUSTER_SECRET", "k3s-token");
            env::set_var("GITEA_ADMIN_TOKEN", "gitea-token");
            env::set_var("GITEA_API_URL", "http://gitea.example.com");
            env::set_var("PUSHGATEWAY_URL", "http://pushgateway.example.com");
        }
    }

    #[test]
    fn config_from_env_defaults() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();

        let config = Config::from_env().unwrap();
        assert_eq!(config.poll_interval_secs, 5);
        assert_eq!(config.max_nodes, 5);
        assert_eq!(config.idle_timeout_mins, 5);
        assert_eq!(config.billing_window_mins, 5);
        assert_eq!(config.provisioning_timeout_secs, 600);
        assert_eq!(config.scale_up_batch_size, 2);
        assert_eq!(config.scale_up_batch_interval_secs, 15);
        assert_eq!(config.hetzner_server_types, ["ccx33"]);
        assert_eq!(config.hetzner_locations, ["nbg1"]);
        assert_eq!(config.placement_cooldown_secs, 300);
        assert_eq!(config.hetzner_image, "ubuntu-24.04");
        assert_eq!(config.gitea_api_url, "http://gitea.example.com");
        assert_eq!(config.runner_namespace, "gitea-runners");
        assert_eq!(config.k3s_agent_args, DEFAULT_K3S_AGENT_ARGS);
    }

    #[test]
    fn config_custom_k3s_agent_args() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var(
                "K3S_AGENT_ARGS",
                "--node-label=node-role=ci-runner --node-taint=ci=true:NoSchedule",
            );
        }

        let config = Config::from_env().unwrap();
        assert_eq!(
            config.k3s_agent_args,
            "--node-label=node-role=ci-runner --node-taint=ci=true:NoSchedule"
        );
    }

    #[test]
    fn config_from_env_custom_values() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var("POLL_INTERVAL_SECS", "10");
            env::set_var("MAX_NODES", "3");
            env::set_var("IDLE_TIMEOUT_MINS", "10");
            env::set_var("HETZNER_SERVER_TYPE", "cx22");
        }

        let config = Config::from_env().unwrap();
        assert_eq!(config.poll_interval_secs, 10);
        assert_eq!(config.max_nodes, 3);
        assert_eq!(config.idle_timeout_mins, 10);
        assert_eq!(config.hetzner_server_types, ["cx22"]);
    }

    #[test]
    fn config_placements_prefer_type_over_location() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var("HETZNER_SERVER_TYPE", "cx53, ccx33");
            env::set_var("HETZNER_LOCATION", "fsn1,nbg1,");
        }

        let config = Config::from_env().unwrap();
        let placements: Vec<_> = config
            .placements()
            .into_iter()
            .map(|p| format!("{}/{}", p.server_type, p.location))
            .collect();
        assert_eq!(
            placements,
            ["cx53/fsn1", "cx53/nbg1", "ccx33/fsn1", "ccx33/nbg1"]
        );
    }

    #[test]
    fn config_empty_server_type_list() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var("HETZNER_SERVER_TYPE", " , ");
        }

        let err = Config::from_env().unwrap_err();
        assert!(err.to_string().contains("HETZNER_SERVER_TYPE"));
    }

    /// A batch of 0 would silently stop all scale-up.
    #[test]
    fn config_rejects_zero_batch_size() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var("SCALE_UP_BATCH_SIZE", "0");
        }

        let err = Config::from_env().unwrap_err();
        assert!(err.to_string().contains("SCALE_UP_BATCH_SIZE"));
    }

    #[test]
    fn config_missing_required_var() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        // Don't set required vars

        let err = Config::from_env().unwrap_err();
        assert!(err.to_string().contains("HETZNER_API_TOKEN"));
    }

    #[test]
    fn config_invalid_numeric_value() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_env();
        set_required_env();
        unsafe {
            env::set_var("MAX_NODES", "not_a_number");
        }

        let err = Config::from_env().unwrap_err();
        assert!(err.to_string().contains("MAX_NODES"));
    }
}
