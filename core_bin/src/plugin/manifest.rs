use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub plugin: PluginMeta,
    pub permissions: Permission,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PluginMeta {
    pub name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub plugin_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Permission {
    pub entities: Vec<String>,
    pub capabilities: Vec<String>,
}

impl Manifest {
    pub fn plugin_type(&self) -> &str {
        &self.plugin.plugin_type
    }

    pub fn is_adapter(&self) -> bool {
        self.plugin.plugin_type == "adapter"
    }

    pub fn is_logic(&self) -> bool {
        self.plugin.plugin_type == "logic"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_MANIFEST: &str = r#"
[plugin]
name = "test-plugin"
version = "1.0.0"
type = "adapter"

[permissions]
entities = ["light.*", "sensor.*"]
capabilities = ["network", "timer"]
"#;

    #[test]
    fn test_parse_manifest() {
        let manifest: Manifest = toml::from_str(TEST_MANIFEST).unwrap();
        assert_eq!(manifest.plugin.name, "test-plugin");
        assert_eq!(manifest.plugin.version, "1.0.0");
        assert_eq!(manifest.plugin.plugin_type, "adapter");
    }

    #[test]
    fn test_plugin_type_detection() {
        let manifest: Manifest = toml::from_str(TEST_MANIFEST).unwrap();
        assert!(manifest.is_adapter());
        assert!(!manifest.is_logic());
    }

    #[test]
    fn test_permissions() {
        let manifest: Manifest = toml::from_str(TEST_MANIFEST).unwrap();
        assert_eq!(manifest.permissions.entities.len(), 2);
        assert_eq!(manifest.permissions.capabilities.len(), 2);
    }
}
