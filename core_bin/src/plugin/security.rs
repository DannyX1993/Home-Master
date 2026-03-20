//! # Security Gateway
//!
//! This module implements HomeMaster's security model for plugins.
//! It enforces access control based on the capability-based security model.
//!
//! ## Security Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      Plugin Request                              │
//! │  "get_entity(light.living_room)"                                 │
//! └─────────────────────────────────────────────────────────────────┘
//!                                │
//!                                ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                    Security Gateway                             │
//! │                                                                 │
//! │  1. Check entity permissions                                    │
//! │     manifest.permissions.entities = ["light.*", "sensor.*"]    │
//! │     entity_id = "light.living_room"                             │
//! │     matches? YES ────────────────────────────────────────────────│
//! │                                                                  │
//! │  2. Check capabilities                                          │
//! │     manifest.permissions.capabilities = ["network"]              │
//! │     required_capability = "network"                             │
//! │     has? YES ────────────────────────────────────────────────────│
//! │                                                                  │
//! │  3. Log and allow                                              │
//! └─────────────────────────────────────────────────────────────────┘
//!                                │
//!                                ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                    Host Function Execution                        │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Denial Patterns
//!
//! Access is denied if:
//!
//! - Entity ID doesn't match any pattern in `permissions.entities`
//! - Required capability is not in `permissions.capabilities`
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                    Security Violation                            │
//! │                                                                 │
//! │  Plugin: "my-plugin"                                           │
//! │  Requested: entity "switch.main"                                │
//! │  Allowed: ["light.*", "sensor.*"]                               │
//! │  Result: DENIED (switch.main doesn't match)                     │
//! │                                                                 │
//! │  Error: "plugin 'my-plugin' does not have access to entity      │
//! │         'switch.main'"                                          │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Entity Pattern Matching
//!
//! Patterns use glob-style matching:
//!
//! | Pattern | Matches | Does NOT Match |
//! |---------|--------|-----------------|
//! | `"*"` | All entities | - |
//! | `"light.*"` | `light.living`, `light.bedroom` | `switch.main` |
//! | `"sensor.kitchen"` | `sensor.kitchen` only | `sensor.bedroom` |
//!
//! The `*` wildcard matches any characters after the prefix.

use crate::plugin::manifest::Manifest;
use crate::plugin::{PluginError, Result};

// ============================================================================
// Security Gateway
// ============================================================================

/// The security gateway enforces access control policies for plugins.
///
/// This struct is a stateless checker that validates plugin requests
/// against their declared permissions.
///
/// # Usage
///
/// The gateway is used internally by [`PluginManager`] to validate:
/// - Entity access attempts
/// - Capability usage
///
/// ```rust,ignore
/// use core_bin::plugin::SecurityGateway;
///
/// let gateway = SecurityGateway::new();
/// let manifest = load_manifest("plugin.toml")?;
///
/// // Check if plugin can access an entity
/// if gateway.check_access(&manifest, "light.living_room").is_ok() {
///     // Access granted
/// }
/// ```
pub struct SecurityGateway;

impl SecurityGateway {
    /// Creates a new SecurityGateway instance.
    ///
    /// The gateway is stateless, so a single instance can be shared
    /// across all plugin validation.
    #[inline]
    pub fn new() -> Self {
        Self
    }

    /// Validates that a plugin can access the given entity.
    ///
    /// This checks if the entity ID matches any pattern in the manifest's
    /// entity permissions.
    ///
    /// # Arguments
    ///
    /// * `manifest` - The plugin's manifest with permissions
    /// * `entity_id` - The entity identifier to check
    ///
    /// # Returns
    ///
    /// `true` if access is allowed, `false` otherwise.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if gateway.validate_entity_access(&manifest, "light.living_room") {
    ///     // Plugin is allowed to access this entity
    /// }
    /// ```
    #[inline]
    pub fn validate_entity_access(&self, manifest: &Manifest, entity_id: &str) -> bool {
        entity_matches_patterns(entity_id, &manifest.permissions.entities)
    }

    /// Validates that a plugin has the given capability.
    ///
    /// Capabilities grant access to special features like network access.
    ///
    /// # Arguments
    ///
    /// * `manifest` - The plugin's manifest with permissions
    /// * `capability` - The capability to check
    ///
    /// # Returns
    ///
    /// `true` if the plugin has this capability, `false` otherwise.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if gateway.validate_capability(&manifest, "network") {
    ///     // Plugin can make network requests
    /// }
    /// ```
    #[inline]
    pub fn validate_capability(&self, manifest: &Manifest, capability: &str) -> bool {
        manifest
            .permissions
            .capabilities
            .contains(&capability.to_string())
    }

    /// Checks entity access and returns success or error.
    ///
    /// Use this when you need a [`Result`] instead of a boolean.
    ///
    /// # Arguments
    ///
    /// * `manifest` - The plugin's manifest with permissions
    /// * `entity_id` - The entity identifier to check
    ///
    /// # Returns
    ///
    /// - `Ok(())` if access is allowed
    /// - `Err(PluginError::Security)` if access is denied
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// match gateway.check_access(&manifest, entity_id) {
    ///     Ok(()) => { /* proceed with access */ }
    ///     Err(e) => { /* log error, deny access */ }
    /// }
    /// ```
    pub fn check_access(&self, manifest: &Manifest, entity_id: &str) -> Result<()> {
        if !self.validate_entity_access(manifest, entity_id) {
            return Err(PluginError::Security(format!(
                "plugin '{}' does not have access to entity '{}'",
                manifest.plugin.name, entity_id
            )));
        }
        Ok(())
    }

    /// Checks capability and returns success or error.
    ///
    /// Use this when you need a [`Result`] instead of a boolean.
    ///
    /// # Arguments
    ///
    /// * `manifest` - The plugin's manifest with permissions
    /// * `capability` - The capability to check
    ///
    /// # Returns
    ///
    /// - `Ok(())` if the plugin has the capability
    /// - `Err(PluginError::Security)` if not
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// match gateway.check_capability(&manifest, "network") {
    ///     Ok(()) => { /* allow network operations */ }
    ///     Err(e) => { /* deny, plugin lacks permission */ }
    /// }
    /// ```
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

impl Default for SecurityGateway {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Pattern Matching
// ============================================================================

/// Checks if an entity ID matches any pattern in the list.
///
/// This function implements glob-style pattern matching where:
/// - `*` matches any sequence of characters
/// - Patterns are checked in order, first match wins
///
/// # Arguments
///
/// * `entity_id` - The entity identifier to match (e.g., "light.living_room")
/// * `patterns` - List of patterns to match against
///
/// # Returns
///
/// `true` if any pattern matches, `false` otherwise.
///
/// # Pattern Matching Rules
///
/// | Pattern | Description | Examples |
/// |---------|-------------|----------|
/// | `"*"` | Wildcard - matches everything | `light.living`, `switch.main` |
/// | `"light.*"` | Prefix - matches if starts with | `light.living`, `light.bedroom` |
/// | `"sensor.kitchen"` | Exact - must match exactly | `sensor.kitchen` |
pub fn entity_matches_patterns(entity_id: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        if pattern.contains('*') {
            // Prefix matching: "light.*" matches "light.living"
            let prefix = pattern.trim_end_matches('*');
            entity_id.starts_with(prefix)
        } else {
            // Exact matching: "sensor.kitchen" matches "sensor.kitchen"
            entity_id == pattern
        }
    })
}

// ============================================================================
// Tests
// ============================================================================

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
        // Wildcard matches everything
        assert!(entity_matches_patterns("anything", &["*".to_string()]));

        // Prefix matching with dot
        assert!(entity_matches_patterns(
            "light.living",
            &["light.*".to_string()]
        ));
        assert!(entity_matches_patterns(
            "light.anything",
            &["light.*".to_string()]
        ));

        // Exact matching
        assert!(entity_matches_patterns("light", &["light".to_string()]));

        // No match - switch doesn't start with light
        assert!(!entity_matches_patterns("switch", &["light.*".to_string()]));

        // Exact match for sensor
        assert!(entity_matches_patterns(
            "sensor.kitchen",
            &["sensor.kitchen".to_string()]
        ));

        // No match - different sensor
        assert!(!entity_matches_patterns(
            "sensor.bedroom",
            &["sensor.kitchen".to_string()]
        ));
    }

    #[test]
    fn test_validate_entity_access() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        // Should match
        assert!(gateway.validate_entity_access(&manifest, "light.living"));
        assert!(gateway.validate_entity_access(&manifest, "light.kitchen"));
        assert!(gateway.validate_entity_access(&manifest, "sensor.kitchen"));

        // Should not match
        assert!(!gateway.validate_entity_access(&manifest, "sensor.bedroom"));
        assert!(!gateway.validate_entity_access(&manifest, "switch.main"));
    }

    #[test]
    fn test_validate_capability() {
        let gateway = SecurityGateway::new();
        let manifest = test_manifest();

        // Has capability
        assert!(gateway.validate_capability(&manifest, "network"));
        assert!(gateway.validate_capability(&manifest, "timer"));

        // Missing capability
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

        // Verify error message
        match result {
            Err(PluginError::Security(msg)) => {
                assert!(msg.contains("switch.main"));
            }
            _ => panic!("Expected Security error"),
        }
    }
}
