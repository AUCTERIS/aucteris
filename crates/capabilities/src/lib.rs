//! Aucteris-owned plugin capability contracts.
//!
//! This crate deliberately has no dependency on Komet or any runtime. It keeps
//! plugin identity, bot assignment and per-session availability in Aucteris;
//! adapters can translate a resolved plan to their runtime-specific protocol.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Skill,
    Connector,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub display_name: String,
    pub kind: PluginKind,
    /// Tool names declared by this plugin. Empty skills may be prompt-only.
    pub tools: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginAssignment {
    pub bot_id: u32,
    pub plugin_id: String,
    pub enabled: bool,
    /// Empty means this bot has no permission to call any plugin tool.
    pub allowed_tools: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Available,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectivePlugin {
    pub manifest: PluginManifest,
    pub allowed_tools: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginResolution {
    pub effective: Vec<EffectivePlugin>,
    pub unavailable: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    EmptyId,
    EmptyDisplayName,
    DuplicatePlugin(String),
    UnknownPlugin(String),
    DuplicateTool { plugin_id: String, tool: String },
    UnknownTool { plugin_id: String, tool: String },
}

#[derive(Debug, Default, Clone)]
pub struct PluginCatalog {
    plugins: BTreeMap<String, PluginManifest>,
    assignments: BTreeMap<(u32, String), PluginAssignment>,
}

impl PluginCatalog {
    pub fn register(&mut self, manifest: PluginManifest) -> Result<(), CatalogError> {
        if manifest.id.trim().is_empty() {
            return Err(CatalogError::EmptyId);
        }
        if manifest.display_name.trim().is_empty() {
            return Err(CatalogError::EmptyDisplayName);
        }
        let mut tools = BTreeSet::new();
        for tool in &manifest.tools {
            if !tools.insert(tool.clone()) {
                return Err(CatalogError::DuplicateTool {
                    plugin_id: manifest.id.clone(),
                    tool: tool.clone(),
                });
            }
        }
        if self.plugins.contains_key(&manifest.id) {
            return Err(CatalogError::DuplicatePlugin(manifest.id));
        }
        self.plugins.insert(manifest.id.clone(), manifest);
        Ok(())
    }

    pub fn assign(&mut self, assignment: PluginAssignment) -> Result<(), CatalogError> {
        let manifest = self
            .plugins
            .get(&assignment.plugin_id)
            .ok_or_else(|| CatalogError::UnknownPlugin(assignment.plugin_id.clone()))?;
        for tool in &assignment.allowed_tools {
            if !manifest.tools.contains(tool) {
                return Err(CatalogError::UnknownTool {
                    plugin_id: assignment.plugin_id.clone(),
                    tool: tool.clone(),
                });
            }
        }
        self.assignments.insert(
            (assignment.bot_id, assignment.plugin_id.clone()),
            assignment,
        );
        Ok(())
    }

    pub fn remove_assignment(&mut self, bot_id: u32, plugin_id: &str) -> bool {
        self.assignments
            .remove(&(bot_id, plugin_id.to_string()))
            .is_some()
    }

    /// Resolve only enabled assignments, and only when the runtime adapter has
    /// verified that it can isolate and provide the plugin for this session.
    pub fn resolve_for_session(
        &self,
        bot_id: u32,
        availability: &BTreeMap<String, Availability>,
    ) -> PluginResolution {
        let mut effective = Vec::new();
        let mut unavailable = Vec::new();

        for ((assigned_bot, plugin_id), assignment) in &self.assignments {
            if *assigned_bot != bot_id || !assignment.enabled {
                continue;
            }
            let Some(manifest) = self.plugins.get(plugin_id) else {
                continue;
            };
            if availability.get(plugin_id) != Some(&Availability::Available) {
                unavailable.push(plugin_id.clone());
                continue;
            }
            let allowed_tools = assignment.allowed_tools.clone();
            effective.push(EffectivePlugin {
                manifest: manifest.clone(),
                allowed_tools,
            });
        }

        PluginResolution {
            effective,
            unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str, tools: &[&str]) -> PluginManifest {
        PluginManifest {
            id: id.into(),
            display_name: id.into(),
            kind: PluginKind::Connector,
            tools: tools.iter().map(|tool| (*tool).into()).collect(),
        }
    }

    fn assignment(bot_id: u32, plugin_id: &str, enabled: bool, tools: &[&str]) -> PluginAssignment {
        PluginAssignment {
            bot_id,
            plugin_id: plugin_id.into(),
            enabled,
            allowed_tools: tools.iter().map(|tool| (*tool).into()).collect(),
        }
    }

    #[test]
    fn assigned_available_plugin_is_resolved_with_only_allowed_tools() {
        let mut catalog = PluginCatalog::default();
        catalog
            .register(manifest("composio.mail", &["search", "send"]))
            .unwrap();
        catalog
            .assign(assignment(7, "composio.mail", true, &["search"]))
            .unwrap();
        let availability = BTreeMap::from([("composio.mail".into(), Availability::Available)]);

        let resolved = catalog.resolve_for_session(7, &availability);

        assert_eq!(resolved.effective.len(), 1);
        assert_eq!(
            resolved.effective[0].allowed_tools,
            BTreeSet::from(["search".into()])
        );
        assert!(resolved.unavailable.is_empty());
    }

    #[test]
    fn unassigned_disabled_and_unavailable_plugins_are_not_effective() {
        let mut catalog = PluginCatalog::default();
        catalog.register(manifest("skill.research", &[])).unwrap();
        catalog
            .register(manifest("composio.mail", &["search"]))
            .unwrap();
        catalog
            .assign(assignment(7, "composio.mail", false, &[]))
            .unwrap();
        catalog
            .assign(assignment(8, "skill.research", true, &[]))
            .unwrap();

        let resolved = catalog.resolve_for_session(7, &BTreeMap::new());
        assert!(resolved.effective.is_empty());
        assert!(resolved.unavailable.is_empty());
    }

    #[test]
    fn empty_tool_allowlist_does_not_grant_every_declared_tool() {
        let mut catalog = PluginCatalog::default();
        catalog
            .register(manifest("composio.mail", &["search", "send"]))
            .unwrap();
        catalog
            .assign(assignment(7, "composio.mail", true, &[]))
            .unwrap();
        let availability = BTreeMap::from([("composio.mail".into(), Availability::Available)]);

        let resolved = catalog.resolve_for_session(7, &availability);

        assert!(resolved.effective[0].allowed_tools.is_empty());
    }

    #[test]
    fn assigned_plugin_without_verified_runtime_support_is_reported_unavailable() {
        let mut catalog = PluginCatalog::default();
        catalog.register(manifest("skill.research", &[])).unwrap();
        catalog
            .assign(assignment(7, "skill.research", true, &[]))
            .unwrap();

        let resolved = catalog.resolve_for_session(7, &BTreeMap::new());

        assert!(resolved.effective.is_empty());
        assert_eq!(resolved.unavailable, vec!["skill.research"]);
    }

    #[test]
    fn assignment_cannot_grant_tools_not_declared_by_the_plugin() {
        let mut catalog = PluginCatalog::default();
        catalog
            .register(manifest("composio.mail", &["search"]))
            .unwrap();

        let result = catalog.assign(assignment(7, "composio.mail", true, &["send"]));

        assert_eq!(
            result,
            Err(CatalogError::UnknownTool {
                plugin_id: "composio.mail".into(),
                tool: "send".into(),
            })
        );
    }

    #[test]
    fn removing_assignment_revokes_the_plugin_for_later_sessions() {
        let mut catalog = PluginCatalog::default();
        catalog.register(manifest("skill.research", &[])).unwrap();
        catalog
            .assign(assignment(7, "skill.research", true, &[]))
            .unwrap();
        let availability = BTreeMap::from([("skill.research".into(), Availability::Available)]);
        assert_eq!(
            catalog
                .resolve_for_session(7, &availability)
                .effective
                .len(),
            1
        );

        assert!(catalog.remove_assignment(7, "skill.research"));

        assert!(
            catalog
                .resolve_for_session(7, &availability)
                .effective
                .is_empty()
        );
    }
}
