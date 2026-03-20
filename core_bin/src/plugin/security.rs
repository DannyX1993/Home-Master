use crate::plugin::manifest::Manifest;
use crate::plugin::{PluginError, Result};

pub struct SecurityGateway;

impl SecurityGateway {
    pub fn new() -> Self {
        Self
    }

    pub fn validate_entity_access(&self, manifest: &Manifest, entity_id: &str) -> bool {
        entity_matches_patterns(entity_id, &manifest.permissions.entities)
    }

    pub fn validate_capability(&self, manifest: &Manifest, capability: &str) -> bool {
        manifest
            .permissions
            .capabilities
            .contains(&capability.to_string())
    }

    pub fn check_access(&self, manifest: &Manifest, entity_id: &str) -> Result<()> {
        if !self.validate_entity_access(manifest, entity_id) {
            return Err(PluginError::Security(format!(
                "plugin '{}' does not have access to entity '{}'",
                manifest.plugin.name, entity_id
            )));
        }
        Ok(())
    }

    pub fn check_capability(&self, manifest: &Manifest, capability: &str) -> Result<()> {
        if !self.validate_capability(manifest, capability) {
            return Err(PluginError::Security(format!(
                "plugin '{}' does not have capability '{}'",
                manifest.plugin.name, capability
            )));
        }
        Ok(())
    }
}

pub fn entity_matches_patterns(entity_id: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        if pattern.contains('*') {
            let prefix = pattern.trim_end_matches('*');
            entity_id.starts_with(prefix)
        } else {
            entity_id == pattern
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::manifest::{Manifest, Permission, PluginMeta};

    fn test_manifest() -> Manifest {
        Manifest {
            plugin: PluginMeta {
                name: "test".to_string(),
                version: "1.0.0".to_string(),
                plugin_type: "adapter".to_string(),
            },
            permissions: Permission {
                entities: vec!["light.*".to_string(), "sensor.kitchen".to_string()],
                capabilities: vec!["network".to_string(), "timer".to_string()],
            },
        }
    }

    #[test]
    fn test_entity_pattern_matching() {
        assert!(entity_matches_patterns(
            "light.living",
            &["light.*".to_string()]
        ));
        assert!(entity_matches_patterns("light", &["light".to_string()]));
        assert!(!entity_matches_patterns("switch", &["light.*".to_string()]));
        assert!(entity_matches_patterns(
            "sensor.kitchen",
            &["sensor.kitchen".to_string()]
        ));
        assert!(!entity_matches_patterns(
            "sensor.bedroom",
            &["sensor.kitchen".to_string()]
        ));
    }

    #[test]
    fn test_validate_entity_access() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        assert!(gateway.validate_entity_access(&manifest, "light.living"));
        assert!(gateway.validate_entity_access(&manifest, "light.kitchen"));
        assert!(gateway.validate_entity_access(&manifest, "sensor.kitchen"));
        assert!(!gateway.validate_entity_access(&manifest, "sensor.bedroom"));
        assert!(!gateway.validate_entity_access(&manifest, "switch.main"));
    }

    #[test]
    fn test_validate_capability() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        assert!(gateway.validate_capability(&manifest, "network"));
        assert!(gateway.validate_capability(&manifest, "timer"));
        assert!(!gateway.validate_capability(&manifest, "filesystem"));
    }

    #[test]
    fn test_check_access_success() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        assert!(gateway.check_access(&manifest, "light.living").is_ok());
    }

    #[test]
    fn test_check_access_failure() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        let result = gateway.check_access(&manifest, "switch.main");
        assert!(result.is_err());
    }
}
