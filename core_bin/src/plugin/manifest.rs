//! # Plugin Manifest
//!
//! This module defines the TOML manifest format for HomeMaster plugins.
//! The manifest declares plugin metadata, permissions, and capabilities.
//!
//! ## Manifest Format
//!
//! Each plugin must have a `plugin.toml` file in its directory:
//!
//! ```toml
//! [plugin]
//! name = "my-plugin"
//! version = "1.0.0"
//! type = "adapter"  # or "logic"
//!
//! [permissions]
//! entities = ["light.*", "sensor.*"]
//! capabilities = ["network"]
//! ```
//!
//! ## Permissions System
//!
//! HomeMaster uses a capability-based security model:
//!
//! - **Entity Permissions**: Plugins declare which entities they can access
//!   using glob patterns (e.g., `"light.*"` matches all light entities)
//!
//! - **Capability Permissions**: Plugins declare special capabilities they need
//!   (e.g., `"network"` for internet access, `"timer"` for scheduled tasks)
//!
//! ## Loading Manifests
//!
//! Use [`load_manifest()`] from the parent module:
//!
//! ```rust,ignore
//! use core_bin::plugin::load_manifest;
//!
//! let manifest = load_manifest("plugins/my_plugin/plugin.toml")?;
//! ```

use serde::Deserialize;

// ============================================================================
// Manifest Structure
// ============================================================================

/// The root structure of a plugin manifest.
///
/// A manifest declares all information needed to load and run a plugin:
/// - Plugin metadata (name, version, type)
/// - Security permissions (entity access, capabilities)
///
/// # Example
///
/// ```toml
/// [plugin]
/// name = "mqtt-adapter"
/// version = "2.1.0"
/// type = "adapter"
///
/// [permissions]
/// entities = ["sensor.*", "light.*"]
/// capabilities = ["network"]
/// ```
///
/// # Loading
///
/// ```rust,ignore
/// use core_bin::plugin::load_manifest;
///
/// let manifest = load_manifest("plugin.toml")?;
/// assert_eq!(manifest.plugin.name, "mqtt-adapter");
/// ```
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    /// Plugin metadata section
    pub plugin: PluginMeta,

    /// Security permissions section
    pub permissions: Permission,
}

/// Metadata about the plugin itself.
#[derive(Debug, Clone, Deserialize)]
pub struct PluginMeta {
    /// Unique name identifying the plugin.
    ///
    /// Must be lowercase with hyphens allowed.
    /// Used for logging, identification, and conflict detection.
    ///
    /// # Example
    ///
    /// ```toml
    /// name = "mqtt-bridge"
    /// ```
    pub name: String,

    /// Semantic version of the plugin.
    ///
    /// Follows semver format: MAJOR.MINOR.PATCH
    /// Used for compatibility checking and update notifications.
    ///
    /// # Example
    ///
    /// ```toml
    /// version = "1.2.3"
    /// ```
    pub version: String,

    /// Plugin type determining its role in the system.
    ///
    /// Valid values:
    /// - `"adapter"`: I/O bridge plugin (connects to external systems)
    /// - `"logic"`: Automation plugin (implements rules/logic)
    ///
    /// # Example
    ///
    /// ```toml
    /// type = "adapter"
    /// ```
    #[serde(rename = "type")]
    pub plugin_type: String,
}

/// Security permissions for a plugin.
///
/// Defines what resources a plugin is allowed to access.
#[derive(Debug, Clone, Deserialize)]
pub struct Permission {
    /// List of entity patterns the plugin can access.
    ///
    /// Patterns use glob syntax:
    /// - `"*"`: Access all entities
    /// - `"light.*"`: Access entities starting with "light."
    /// - `"sensor.kitchen"`: Access specific entity only
    ///
    /// # Example
    ///
    /// ```toml
    /// entities = ["light.*", "sensor.kitchen", "switch.main"]
    /// ```
    ///
    /// # Security
    ///
    /// Plugins can only interact with entities matching these patterns.
    /// Access to non-permitted entities will be denied by the Security Gateway.
    pub entities: Vec<String>,

    /// List of special capabilities the plugin requires.
    ///
    /// Capabilities grant access to system features:
    /// - `"network"`: Access network resources (for cloud adapters)
    /// - `"timer"`: Create timers for scheduled operations
    ///
    /// # Example
    ///
    /// ```toml
    /// capabilities = ["network", "timer"]
    /// ```
    ///
    /// # Security
    ///
    /// Plugins should request only the minimum capabilities needed.
    /// Unused capabilities increase the attack surface.
    pub capabilities: Vec<String>,
}

impl Manifest {
    /// Returns the plugin type string.
    ///
    /// See [`PluginMeta::plugin_type`] for valid values.
    #[inline]
    pub fn plugin_type(&self) -> &str {
        &self.plugin.plugin_type
    }

    /// Returns true if this is an adapter plugin.
    ///
    /// Adapter plugins bridge HomeMaster to external systems.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if manifest.is_adapter() {
    ///     // Handle as adapter plugin
    /// }
    /// ```
    #[inline]
    pub fn is_adapter(&self) -> bool {
        self.plugin.plugin_type == "adapter"
    }

    /// Returns true if this is a logic plugin.
    ///
    /// Logic plugins implement automation rules.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if manifest.is_logic() {
    ///     // Handle as logic plugin
    /// }
    /// ```
    #[inline]
    pub fn is_logic(&self) -> bool {
        self.plugin.plugin_type == "logic"
    }
}

// ============================================================================
// Tests
// ============================================================================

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

    #[test]
    fn test_wildcard_entity_pattern() {
        let manifest: Manifest = toml::from_str(
            r#"
[plugin]
name = "test"
version = "1.0.0"
type = "adapter"

[permissions]
entities = ["*"]
capabilities = []
"#,
        )
        .unwrap();
        assert!(manifest.permissions.entities.contains(&"*".to_string()));
    }
}
