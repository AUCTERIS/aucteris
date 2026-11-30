//! Desktop integration with the embedded Octelis execution engine.

use crate::application::session::{self, Sessions};
use aucteris_core::{AucterisCore, CoreConfig};
use aucteris_harness::protocol::{PermissionChoice, SandboxLevel, SandboxOptions, SessionRequest};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::sync::mpsc::UnboundedSender;

pub use crate::application::session::{Action, EngineEvent};

#[derive(Debug, Clone, Copy)]
pub struct AgentCli {
    pub id: &'static str,
    pub label: &'static str,
    pub executable: &'static str,
    pub provider: &'static str,
    pub icon: &'static str,
}

pub const SUPPORTED: [AgentCli; 9] = [
    AgentCli {
        id: "claude-code",
        label: "Claude Code",
        executable: "claude",
        provider: "Anthropic",
        icon: "claude-mark",
    },
    AgentCli {
        id: "codex",
        label: "Codex CLI",
        executable: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
    },
    AgentCli {
        id: "opencode",
        label: "OpenCode",
        executable: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
    },
    AgentCli {
        id: "gemini",
        label: "Gemini CLI",
        executable: "gemini",
        provider: "Google",
        icon: "gemini-mark",
    },
    AgentCli {
        id: "devin",
        label: "Devin CLI",
        executable: "devin",
        provider: "Devin",
        icon: "devin-mark",
    },
    AgentCli {
        id: "grok",
        label: "Grok CLI",
        executable: "grok",
        provider: "xAI",
        icon: "bot",
    },
    AgentCli {
        id: "cline",
        label: "Cline",
        executable: "cline",
        provider: "Cline",
        icon: "bot",
    },
    AgentCli {
        id: "copilot",
        label: "GitHub Copilot",
        executable: "copilot",
        provider: "GitHub",
        icon: "bot",
    },
    AgentCli {
        id: "hermes",
        label: "Hermes",
        executable: "hermes",
        provider: "Nous Research",
        icon: "bot",
    },
];

#[derive(Debug, Clone, Copy)]
pub struct AgentModel {
    pub id: &'static str,
    pub runtime_id: &'static str,
    pub provider: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub badge: Option<&'static str>,
}

pub const SUPPORTED_MODELS: &[AgentModel] = &[
    // OpenCode models
    AgentModel {
        id: "opencode:adaptive",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "OpenCode (Adaptive)",
        description: "OpenCode selects the best model per task",
        badge: Some("Auto"),
    },
    AgentModel {
        id: "opencode:claude-3-7-sonnet",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "Claude 3.7 Sonnet",
        description: "Hybrid reasoning model via OpenCode",
        badge: Some("*1"),
    },
    AgentModel {
        id: "opencode:claude-3-5-sonnet",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "Claude 3.5 Sonnet",
        description: "Industry-leading coding model via OpenCode",
        badge: None,
    },
    AgentModel {
        id: "opencode:gpt-4o",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "GPT-4o",
        description: "Multimodal high-speed model via OpenCode",
        badge: None,
    },
    AgentModel {
        id: "opencode:o3-mini",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "o3-mini",
        description: "High-reasoning coding model via OpenCode",
        badge: Some("*2"),
    },
    AgentModel {
        id: "opencode:deepseek-r1",
        runtime_id: "opencode",
        provider: "OpenCode",
        icon: "opencode-mark",
        label: "DeepSeek R1",
        description: "Open-weights reasoning model via OpenCode",
        badge: None,
    },
    // Anthropic / Claude Code models
    AgentModel {
        id: "claude-code:claude-3-7-sonnet",
        runtime_id: "claude-code",
        provider: "Anthropic",
        icon: "claude-mark",
        label: "Claude 3.7 Sonnet",
        description: "Most intelligent hybrid reasoning model",
        badge: Some("*1"),
    },
    AgentModel {
        id: "claude-code:claude-3-5-sonnet",
        runtime_id: "claude-code",
        provider: "Anthropic",
        icon: "claude-mark",
        label: "Claude 3.5 Sonnet",
        description: "Industry-leading intelligence and coding performance",
        badge: None,
    },
    AgentModel {
        id: "claude-code:claude-3-5-haiku",
        runtime_id: "claude-code",
        provider: "Anthropic",
        icon: "claude-mark",
        label: "Claude 3.5 Haiku",
        description: "Fastest and most responsive model",
        badge: Some("Fast"),
    },
    AgentModel {
        id: "claude-code:claude-3-opus",
        runtime_id: "claude-code",
        provider: "Anthropic",
        icon: "claude-mark",
        label: "Claude 3 Opus",
        description: "Powerful model for complex analysis",
        badge: None,
    },
    // OpenAI / Codex models
    AgentModel {
        id: "codex:gpt-5.6-terra",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "GPT-5.6-Terra",
        description: "Balanced agentic coding model for everyday work",
        badge: Some("*1"),
    },
    AgentModel {
        id: "codex:gpt-5.6-luna",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "GPT-5.6-Luna",
        description: "Fast and affordable agentic coding model",
        badge: None,
    },
    AgentModel {
        id: "codex:gpt-5.5",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "GPT-5.5",
        description: "Frontier model for complex coding and research",
        badge: None,
    },
    AgentModel {
        id: "codex:o3-mini",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "o3-mini",
        description: "High reasoning STEM and coding model",
        badge: Some("*2"),
    },
    AgentModel {
        id: "codex:o1",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "o1",
        description: "Frontier reasoning model for hard problems",
        badge: None,
    },
    AgentModel {
        id: "codex:gpt-4o",
        runtime_id: "codex",
        provider: "OpenAI",
        icon: "openai-mark",
        label: "GPT-4o",
        description: "Multimodal flagship model",
        badge: None,
    },
    // Google / Gemini models
    AgentModel {
        id: "gemini:gemini-2.5-pro",
        runtime_id: "gemini",
        provider: "Google",
        icon: "gemini-mark",
        label: "Gemini 2.5 Pro",
        description: "Next-gen multimodal coding and reasoning",
        badge: Some("*1"),
    },
    AgentModel {
        id: "gemini:gemini-2.0-flash",
        runtime_id: "gemini",
        provider: "Google",
        icon: "gemini-mark",
        label: "Gemini 2.0 Flash",
        description: "Ultra-fast lightweight coding model",
        badge: Some("Fast"),
    },
    AgentModel {
        id: "gemini:gemini-2.0-flash-thinking",
        runtime_id: "gemini",
        provider: "Google",
        icon: "gemini-mark",
        label: "Gemini 2.0 Flash Thinking",
        description: "Dedicated reasoning mode for complex logic",
        badge: Some("*2"),
    },
    AgentModel {
        id: "gemini:gemini-1.5-pro",
        runtime_id: "gemini",
        provider: "Google",
        icon: "gemini-mark",
        label: "Gemini 1.5 Pro",
        description: "2M context window for massive repos",
        badge: None,
    },
    // Devin models (as in Komet)
    AgentModel {
        id: "devin:swe-2-flash-medium",
        runtime_id: "devin",
        provider: "Devin",
        icon: "devin-mark",
        label: "SWE-2 Flash Medium",
        description: "Devin's fast autonomous coding model",
        badge: Some("*2"),
    },
    AgentModel {
        id: "devin:swe-1-7-medium",
        runtime_id: "devin",
        provider: "Devin",
        icon: "devin-mark",
        label: "SWE-1.7 Medium",
        description: "Devin's deep autonomous coding model",
        badge: Some("*1"),
    },
];

/// One model offered in the picker: the static catalog merged with whatever
/// the installed CLI reported at startup.
#[derive(Debug, Clone)]
pub struct ModelChoice {
    pub id: String,
    pub provider: String,
    pub icon: &'static str,
    pub label: String,
    pub description: String,
    pub badge: Option<String>,
}

pub struct Engine {
    core: AucterisCore,
    data_dir: PathBuf,
    available: Vec<AgentCli>,
    sessions: Sessions,
    composio_credentials: aucteris_runtime::composio_credentials::ComposioCredentials,
    /// Models each CLI reported, keyed by runtime base id.
    live_models: Mutex<HashMap<String, Vec<ModelChoice>>>,
}

pub struct BotRunConfig {
    pub bot_id: u32,
    pub runtime: String,
    pub folder: String,
    pub folder_grants: Vec<crate::domain::model::FolderGrant>,
    pub name: String,
    pub role: String,
    pub personality: String,
    pub response_style: String,
    pub working_method: String,
    pub instructions: String,
    pub skills: Vec<String>,
    /// Persisted bot grants are deliberately not forwarded to a CLI until a
    /// safe run-scoped local tool transport is available.
    #[allow(dead_code)]
    pub composio_connectors: Vec<String>,
    /// Absolute paths the person attached to this turn.
    pub attachments: Vec<String>,
    /// Harness-native session id from the chat's previous turn.
    pub resume: Option<String>,
    pub sandbox: SandboxLevel,
    /// This run is an Aucteris profile interview; runtime tools must be disabled.
    pub setup_interview: bool,
}

/// Absolute, existing, de-duplicated attachment paths.
///
/// The picker already stores absolute paths, but a file can disappear or a
/// chat can be restored on another machine. Dropping the missing entry is
/// better than failing the whole run; the prompt still names it.
pub(crate) fn canonical_attachments(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in paths {
        let Ok(path) = std::fs::canonicalize(path) else {
            continue;
        };
        if !path.is_file() {
            continue;
        }
        let value = path.to_string_lossy().into_owned();
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

impl Engine {
    /// No currently exposed runtime has verified confinement for both file
    /// tools and shell/process access to selected paths. Keep scoped grants
    /// disabled until that end-to-end guarantee is established.
    pub fn supports_scoped_folders(_runtime: &str) -> bool {
        false
    }

    /// Full access is the only level that answers approvals automatically;
    /// every other level keeps permission cards in the loop.
    pub(crate) fn requires_approval(level: SandboxLevel) -> bool {
        level != SandboxLevel::DangerFullAccess
    }

    /// Folder grants only apply in WorkspaceWrite, and only for runtimes whose
    /// confinement is actually proven. Full access needs no grant list.
    pub(crate) fn folder_grants_apply(level: SandboxLevel, runtime: &str) -> bool {
        level == SandboxLevel::WorkspaceWrite && Self::supports_scoped_folders(runtime)
    }

    pub fn open() -> anyhow::Result<Self> {
        let data_dir = crate::infrastructure::storage::AppStorage::data_dir();
        let core = AucterisCore::open(CoreConfig::new(&data_dir))?;
        let available = SUPPORTED
            .into_iter()
            .filter(|cli| executable_on_path(cli.executable))
            .collect();
        Ok(Self {
            core,
            data_dir,
            available,
            sessions: Sessions::new()?,
            composio_credentials:
                aucteris_runtime::composio_credentials::ComposioCredentials::default(),
            live_models: Mutex::new(HashMap::new()),
        })
    }

    pub fn composio_configured(&self) -> anyhow::Result<bool> {
        self.composio_credentials.is_configured()
    }

    /// Composio uses Tokio-based HTTP inside GPUI callbacks, whose executor is
    /// not a Tokio runtime. Run one bounded async operation on a dedicated
    /// current-thread runtime instead of assuming a reactor is present.
    pub async fn run_composio<T, F>(operation: F) -> anyhow::Result<T>
    where
        T: Send + 'static,
        F: std::future::Future<Output = anyhow::Result<T>> + Send + 'static,
    {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        std::thread::Builder::new()
            .name("composio-http".to_owned())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(anyhow::Error::from)
                        .and_then(|runtime| runtime.block_on(operation))
                }))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Composio worker thread panicked")));
                let _ = sender.send(result);
            })?;
        receiver
            .await
            .map_err(|_| anyhow::anyhow!("Composio worker thread stopped unexpectedly"))?
    }

    pub fn composio_runtime_tools_available(&self) -> bool {
        // None of the currently exposed agent CLIs has a verified safe
        // transport to a run-scoped local Composio bridge.
        false
    }

    fn composio_user_id(&self) -> anyhow::Result<String> {
        use std::io::Write;
        let directory = self.data_dir.join("composio");
        std::fs::create_dir_all(&directory)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
        }
        let path = directory.join("local-user-id");
        if let Ok(value) = std::fs::read_to_string(&path) {
            let value = value.trim();
            if !value.is_empty()
                && value.len() <= 64
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Ok(value.to_owned());
            }
        }
        let value = format!("octelis_{}", uuid::Uuid::new_v4().simple());
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .or_else(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .truncate(true)
                        .open(&path)
                } else {
                    Err(error)
                }
            })?;
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(value)
    }

    fn composio_client(&self) -> anyhow::Result<aucteris_runtime::composio::ComposioApi> {
        let key = self
            .composio_credentials
            .read_for_engine()?
            .ok_or_else(|| anyhow::anyhow!("Composio Platform is not configured"))?;
        aucteris_runtime::composio::ComposioApi::new(key.as_str(), self.composio_user_id()?)
    }

    pub async fn configure_composio(&self, api_key: &str) -> anyhow::Result<()> {
        let api = aucteris_runtime::composio::ComposioApi::new(api_key, self.composio_user_id()?)?;
        api.validate_key().await?;
        self.composio_credentials.save_validated(api_key)
    }

    pub fn remove_composio(&self) -> anyhow::Result<()> {
        self.composio_credentials.delete()
    }

    pub async fn composio_catalog(
        &self,
        query: &str,
    ) -> anyhow::Result<Vec<aucteris_runtime::composio::ComposioToolkit>> {
        self.composio_client()?.search_toolkits(query).await
    }

    pub async fn composio_accounts(
        &self,
    ) -> anyhow::Result<Vec<aucteris_runtime::composio::ComposioAccount>> {
        self.composio_client()?.connected_accounts().await
    }

    pub async fn composio_connect(
        &self,
        toolkit_slug: &str,
    ) -> anyhow::Result<aucteris_runtime::composio::ComposioConnectionLink> {
        self.composio_client()?.connect(toolkit_slug).await
    }

    pub async fn composio_disconnect(&self, account_id: &str) -> anyhow::Result<()> {
        self.composio_client()?.disconnect(account_id).await
    }

    pub async fn wait_for_composio_account(
        &self,
        account_id: &str,
    ) -> anyhow::Result<Option<aucteris_runtime::composio::ComposioAccount>> {
        let api = self.composio_client()?;
        for _ in 0..90 {
            if let Some(account) = api.connected_account(account_id).await? {
                if account.status.eq_ignore_ascii_case("active")
                    || account.status.eq_ignore_ascii_case("failed")
                {
                    return Ok(Some(account));
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        Ok(None)
    }

    pub fn available_runtimes(&self) -> &[AgentCli] {
        &self.available
    }

    #[allow(dead_code)]
    pub fn runtime_cli(id: &str) -> Option<&'static AgentCli> {
        SUPPORTED.iter().find(|cli| cli.id == id)
    }

    #[allow(dead_code)]
    pub fn supported_models() -> &'static [AgentModel] {
        SUPPORTED_MODELS
    }

    /// Base runtime id of a stored `runtime` value ("codex:gpt-5.5" → "codex").
    pub fn runtime_base(id: &str) -> &str {
        id.split_once(':').map(|(base, _)| base).unwrap_or(id)
    }

    /// Models one runtime exposes: what its CLI reported first, then the
    /// built-in catalog for whatever it did not.
    pub fn models_for(&self, runtime_id: &str) -> Vec<ModelChoice> {
        let base = Self::runtime_base(runtime_id);
        let mut out = self
            .live_models
            .lock()
            .ok()
            .and_then(|live| live.get(base).cloned())
            .unwrap_or_default();
        for model in SUPPORTED_MODELS.iter().filter(|m| m.runtime_id == base) {
            if out.iter().any(|choice| choice.id == model.id) {
                continue;
            }
            out.push(ModelChoice {
                id: model.id.to_string(),
                provider: model.provider.to_string(),
                icon: model.icon,
                label: model.label.to_string(),
                description: model.description.to_string(),
                badge: model.badge.map(String::from),
            });
        }
        out
    }

    /// Ask every installed CLI which models it accepts. Blocks, so call it
    /// from a background thread. Returns how many models were discovered.
    pub fn discover_models(&self) -> usize {
        let mut discovered = 0;
        for cli in &self.available {
            let Some(harness) = session::runtime_backend(cli.id) else {
                continue;
            };
            let Ok(models) = self.sessions.models(harness.as_ref()) else {
                continue;
            };
            let choices = models
                .into_iter()
                .map(|model| {
                    let label = if model.label.trim().is_empty() {
                        model.id.clone()
                    } else {
                        model.label
                    };
                    ModelChoice {
                        id: format!("{}:{}", cli.id, model.id),
                        provider: cli.provider.to_string(),
                        icon: cli.icon,
                        label,
                        description: model.description.unwrap_or_default(),
                        badge: None,
                    }
                })
                .collect::<Vec<_>>();
            discovered += choices.len();
            if let Ok(mut live) = self.live_models.lock() {
                live.insert(cli.id.to_string(), choices);
            }
        }
        discovered
    }

    /// Whether `id` (bare runtime or `runtime:model`) resolves to a supported
    /// CLI whose executable is on PATH. Model ids never add requirements of
    /// their own — the CLI decides which models it accepts.
    pub fn runtime_usable(id: &str) -> bool {
        let base = Self::runtime_base(id);
        SUPPORTED
            .iter()
            .find(|cli| cli.id == base)
            .map(|cli| executable_on_path(cli.executable))
            .unwrap_or(false)
    }

    pub fn runtime_icon(id: &str) -> &'static str {
        if let Some(model) = SUPPORTED_MODELS.iter().find(|m| m.id == id) {
            return model.icon;
        }
        SUPPORTED
            .iter()
            .find(|cli| cli.id == Self::runtime_base(id))
            .map(|cli| cli.icon)
            .unwrap_or("bot")
    }

    pub fn runtime_label(&self, id: &str) -> String {
        if let Some((base, _)) = id.split_once(':')
            && let Ok(live) = self.live_models.lock()
            && let Some(choice) = live
                .get(base)
                .and_then(|list| list.iter().find(|choice| choice.id == id))
        {
            return format!("{} ({})", choice.label, choice.provider);
        }
        if let Some(model) = SUPPORTED_MODELS.iter().find(|m| m.id == id) {
            return format!("{} ({})", model.label, model.provider);
        }
        SUPPORTED
            .iter()
            .find(|cli| cli.id == id)
            .map(|cli| cli.label.to_string())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    pub fn run_prompt(
        &self,
        chat_id: u32,
        bot: BotRunConfig,
        prompt: String,
        events: UnboundedSender<EngineEvent>,
    ) {
        if let Err(error) = self.run_prompt_inner(chat_id, &bot, &prompt, events.clone()) {
            let _ = events.send(EngineEvent::Finished(Err(format!("{error:#}"))));
        }
    }

    fn run_prompt_inner(
        &self,
        chat_id: u32,
        bot: &BotRunConfig,
        prompt: &str,
        events: UnboundedSender<EngineEvent>,
    ) -> anyhow::Result<()> {
        let adapter_name = Self::runtime_base(&bot.runtime);
        if !SUPPORTED.iter().any(|c| c.id == adapter_name) {
            anyhow::bail!(
                "unsupported runtime {:?}; supported: {:?}",
                adapter_name,
                SUPPORTED.iter().map(|c| c.id).collect::<Vec<_>>()
            );
        }
        let installed_skills = crate::infrastructure::skills::discover()
            .into_iter()
            .filter(|skill| skill.installed_path.is_some())
            .collect::<Vec<_>>();
        let available_skills = installed_skills
            .iter()
            .filter(|skill| {
                bot.skills
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&skill.name))
            })
            .map(|skill| skill.name.clone())
            .collect::<Vec<_>>();
        let workspace = crate::infrastructure::storage::expand_home(&bot.folder);
        let assigned_workspace = crate::infrastructure::storage::AppStorage::bot_workspace_path(
            &self.data_dir,
            bot.bot_id,
        );
        let is_private_workspace = workspace == assigned_workspace;
        std::fs::create_dir_all(&workspace)?;
        crate::infrastructure::skills::materialize(
            &installed_skills,
            &available_skills,
            &workspace,
        )?;
        let full_prompt = compose_prompt(
            &bot.name,
            &bot.role,
            &bot.personality,
            &bot.response_style,
            &bot.working_method,
            &bot.instructions,
            &available_skills,
            prompt,
        );
        #[cfg(unix)]
        if is_private_workspace {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&workspace, std::fs::Permissions::from_mode(0o700))?;
            if let Some(parent) = workspace.parent() {
                std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
            }
        }

        // Only grants that actually resolve inside themselves are effective;
        // an invalid path (missing, relative, symlinked away) is dropped rather
        // than silently passed to the runtime sandbox.
        let writable_grants: Vec<PathBuf> = bot
            .folder_grants
            .iter()
            .filter(|grant| grant.write)
            .filter(|grant| {
                crate::domain::model::authorize(
                    std::slice::from_ref(*grant),
                    Path::new(&grant.path),
                    true,
                )
            })
            .map(|grant| PathBuf::from(&grant.path))
            .collect();

        // One runtime path for every CLI: the vendored runtime driver when it exists,
        // otherwise the core adapter wrapped as a session backend (gemini,
        // mock) — same events, same controls, honestly degraded caps.
        let Some(harness) = session::backend(
            &bot.runtime,
            self.core.runtimes(),
            if Self::folder_grants_apply(bot.sandbox, &bot.runtime) {
                writable_grants.clone()
            } else {
                Vec::new()
            },
        ) else {
            anyhow::bail!("no runtime backend for {:?}", bot.runtime);
        };
        let mcp_external = self.memory_server();
        let effective_sandbox = if bot.setup_interview {
            SandboxLevel::ReadOnly
        } else {
            bot.sandbox
        };
        let mut sandbox_options = SandboxOptions::from_level(effective_sandbox);
        if bot.setup_interview && Self::runtime_base(&bot.runtime) == "claude-code" {
            sandbox_options.set_claude_disallowed_tools(vec![
                "Bash(*)".into(),
                "Task(*)".into(),
                "Write(*)".into(),
                "Edit(*)".into(),
            ]);
        }
        if Self::folder_grants_apply(effective_sandbox, &bot.runtime)
            && Self::runtime_base(&bot.runtime) == "claude-code"
        {
            sandbox_options.set_claude_additional_directories(
                writable_grants
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect(),
            );
        }
        let request = SessionRequest {
            prompt: full_prompt,
            runtime: bot.runtime.clone(),
            harness: None,
            model: bot
                .runtime
                .split_once(':')
                .map(|(_, model)| model.to_string()),
            reasoning: None,
            model_options: Default::default(),
            cwd: workspace.display().to_string(),
            sandbox: if bot.setup_interview {
                SandboxLevel::ReadOnly
            } else {
                bot.sandbox
            },
            sandbox_options: Some(sandbox_options),
            // Full access means exactly that; every other level keeps the
            // harness in its approval mode so the card can gate the call.
            auto_approve: !bot.setup_interview && !Self::requires_approval(bot.sandbox),
            resume: bot.resume.clone(),
            attachments: canonical_attachments(&bot.attachments),
            worktree: None,
            permission_timeout_ms: None,
            use_mcp: !mcp_external.is_empty(),
            mcp: None,
            mcp_external,
            // Scoped grants stay disabled until confinement is proven, and
            // only writable grants may ever become rw mounts: a read-only
            // grant passed through here would silently gain write access.
            allowed_folders: if Self::folder_grants_apply(bot.sandbox, &bot.runtime) {
                writable_grants.clone()
            } else {
                Vec::new()
            },
        };
        self.sessions.start(chat_id, harness, request, events);
        Ok(())
    }

    /// Interrupt this chat's run: protocol-level interrupt on runtime
    /// sessions, process-tree kill on CLI backends.
    /// Memory tools ride the external MCP slot. The binary is deliberately
    /// looked up at run time: a missing server only disables memory.
    fn memory_server(&self) -> Vec<serde_json::Value> {
        let bin = std::env::var("AUCTERIS_MEMORY_BIN").unwrap_or_else(|_| "aucteris-memory".into());
        let Some(bin) = resolve_executable(&bin) else {
            return Vec::new();
        };
        let dir = self.data_dir.join("memory");
        if std::fs::create_dir_all(&dir).is_err() {
            return Vec::new();
        }
        vec![memory_server_config(&bin, &dir)]
    }

    pub fn stop(&self, chat_id: u32) {
        self.sessions.stop(chat_id);
    }

    pub fn steer(&self, chat_id: u32, prompt: String) -> bool {
        self.sessions.steer(chat_id, prompt)
    }

    pub fn can_steer(&self, chat_id: u32) -> bool {
        self.sessions.can_steer(chat_id)
    }

    /// Answer a permission card. `false` when the request is already gone
    /// (run ended, or the harness stopped waiting).
    pub fn answer_permission(&self, request: u64, choice: PermissionChoice) -> bool {
        self.sessions.answer_permission(request, choice)
    }

    /// Answer one question of a pending set. The harness gets the whole set
    /// once the last question is answered.
    pub fn answer_question(
        &self,
        request: u64,
        index: usize,
        labels: Vec<String>,
        free_text: Option<String>,
    ) -> bool {
        self.sessions
            .answer_question(request, index, labels, free_text)
    }
}

/// Build a consistent system-style profile from the bot's saved identity fields.
fn compose_prompt(
    name: &str,
    role: &str,
    personality: &str,
    response_style: &str,
    working_method: &str,
    instructions: &str,
    skills: &[String],
    prompt: &str,
) -> String {
    let guidance = "Aucteris is a general-purpose assistant. Answer the user's request directly in the conversation. For comparisons, tables, JSON, and CSV, include the actual structured result in your answer instead of only creating files or reporting their paths. Do not create or edit files or run commands unless the user explicitly requests an artifact or an action that requires it. When returning HTML in a fenced html block, tell the user to use the Preview control provided with the block.";
    let mut profile = Vec::new();
    if !name.trim().is_empty() {
        profile.push(format!("Identity: {}", name.trim()));
    }
    if !role.trim().is_empty() {
        profile.push(format!("Mission: {}", role.trim()));
    }
    if !personality.trim().is_empty() {
        profile.push(format!("Personality: {}", personality.trim()));
    }
    if !response_style.trim().is_empty() {
        profile.push(format!("Response style: {}", response_style.trim()));
    }
    if !working_method.trim().is_empty() {
        profile.push(format!("Working method: {}", working_method.trim()));
    }
    if !instructions.trim().is_empty() {
        profile.push(format!("Additional instructions: {}", instructions.trim()));
    }
    let skill_guidance = if skills.is_empty() {
        String::new()
    } else {
        format!(
            "\n\nSkills available (read the SKILL.md before using one):\n{}",
            skills
                .iter()
                .map(|name| format!("- {name}: .aucteris/skills/{name}/SKILL.md"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    if profile.is_empty() {
        format!("{guidance}{skill_guidance}\n\nUser request:\n{prompt}")
    } else {
        format!(
            "{guidance}\n\nBot profile:\n{}{}\n\nUser request:\n{prompt}",
            profile.join("\n"),
            skill_guidance
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotProfileUpdate {
    pub personality: String,
    pub response_style: String,
    pub working_method: String,
    pub instructions: String,
}

pub fn parse_bot_profile_update(text: &str) -> anyhow::Result<BotProfileUpdate> {
    const OPEN: &str = "```aucteris-profile";
    const MAX_BLOCK: usize = 16_384;
    const MAX_FIELD: usize = 4_096;
    let start = text
        .find(OPEN)
        .ok_or_else(|| anyhow::anyhow!("profile block missing"))?
        + OPEN.len();
    let remainder = text[start..].trim_start_matches([' ', '\t', '\r', '\n']);
    let end = remainder
        .find("```")
        .ok_or_else(|| anyhow::anyhow!("profile block is not closed"))?;
    let body = remainder[..end].trim();
    if body.len() > MAX_BLOCK {
        anyhow::bail!("profile block is too large");
    }
    let value: serde_json::Value = serde_json::from_str(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("profile must be an object"))?;
    let expected = [
        "personality",
        "response_style",
        "working_method",
        "instructions",
    ];
    if object.len() != expected.len() || expected.iter().any(|key| !object.contains_key(*key)) {
        anyhow::bail!("profile fields do not match the allowed schema");
    }
    let field = |key: &str| -> anyhow::Result<String> {
        let value = object[key]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("{key} must be a string"))?;
        if value.len() > MAX_FIELD {
            anyhow::bail!("{key} is too large");
        }
        Ok(value.to_string())
    };
    Ok(BotProfileUpdate {
        personality: field("personality")?,
        response_style: field("response_style")?,
        working_method: field("working_method")?,
        instructions: field("instructions")?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotSetupQuestion {
    pub question: String,
}

pub fn extract_bot_setup_question(text: &str) -> (String, Option<BotSetupQuestion>) {
    let Ok(question) = parse_bot_setup_question(text) else {
        return (text.to_string(), None);
    };
    let marker = "```aucteris-setup-question";
    let Some(start) = text.find(marker) else {
        return (text.to_string(), None);
    };
    let Some(relative_end) = text[start + marker.len()..].find("```") else {
        return (text.to_string(), None);
    };
    let end = start + marker.len() + relative_end + 3;
    let mut visible = text.to_string();
    visible.replace_range(start..end, "");
    (visible.trim().to_string(), Some(question))
}

pub fn parse_bot_setup_question(text: &str) -> anyhow::Result<BotSetupQuestion> {
    const MARKER: &str = "```aucteris-setup-question";
    let mut matches = text.match_indices(MARKER);
    let Some((start, _)) = matches.next() else {
        anyhow::bail!("setup question proposal not found");
    };
    if matches.next().is_some() {
        anyhow::bail!("multiple setup question proposals found");
    }
    let remainder = &text[start + MARKER.len()..];
    let remainder = remainder.strip_prefix('\n').unwrap_or(remainder);
    let end = remainder
        .find("```")
        .ok_or_else(|| anyhow::anyhow!("setup question proposal is not closed"))?;
    let body = remainder[..end].trim();
    if body.len() > 8192 {
        anyhow::bail!("setup question proposal is too large");
    }
    let value: serde_json::Value = serde_json::from_str(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("setup question must be an object"))?;
    if object.len() != 1 || !object.contains_key("question") {
        anyhow::bail!("setup question fields do not match the allowed schema");
    }
    let question = object["question"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("question must be a string"))?;
    if question.len() > 4096 {
        anyhow::bail!("question is too large");
    }
    if question.trim().is_empty() {
        anyhow::bail!("question must not be empty");
    }
    Ok(BotSetupQuestion {
        question: question.to_string(),
    })
}

#[cfg(test)]
mod setup_profile_tests {
    use super::parse_bot_profile_update;

    #[test]
    fn parses_only_the_four_approved_profile_fields() {
        let profile = parse_bot_profile_update("Summary\n```aucteris-profile\n{\"personality\":\"curious\",\"response_style\":\"concise\",\"working_method\":\"verify\",\"instructions\":\"cite sources\"}\n```").unwrap();
        assert_eq!(profile.personality, "curious");
        assert_eq!(profile.response_style, "concise");
        assert_eq!(profile.working_method, "verify");
        assert_eq!(profile.instructions, "cite sources");
    }

    #[test]
    fn rejects_missing_malformed_and_unapproved_profile_fields() {
        assert!(parse_bot_profile_update("ordinary response only").is_err());
        assert!(parse_bot_profile_update("```aucteris-profile\nnot json\n```").is_err());
        assert!(parse_bot_profile_update("```aucteris-profile\n{\"personality\":\"x\",\"response_style\":\"x\",\"working_method\":\"x\",\"instructions\":\"x\",\"permissions\":\"all\"}\n```").is_err());
    }

    #[test]
    fn rejects_oversized_profile_fields() {
        let oversized = "x".repeat(4097);
        let text = format!(
            "```aucteris-profile\n{{\"personality\":\"{oversized}\",\"response_style\":\"\",\"working_method\":\"\",\"instructions\":\"\"}}\n```"
        );
        assert!(parse_bot_profile_update(&text).is_err());
    }
}

#[cfg(test)]
mod setup_question_tests {
    use super::{extract_bot_setup_question, parse_bot_setup_question};

    #[test]
    fn parses_question_from_a_fenced_proposal_with_surrounding_text() {
        let parsed = parse_bot_setup_question(
            "I have one question.\n```aucteris-setup-question\n{\"question\":\"What tone should I use?\"}\n```\nThanks!",
        )
        .unwrap();
        assert_eq!(parsed.question, "What tone should I use?");
    }

    #[test]
    fn rejects_missing_malformed_and_invalid_schema_proposals() {
        assert!(parse_bot_setup_question("ordinary text?").is_err());
        assert!(parse_bot_setup_question("```aucteris-setup-question\nnope\n```").is_err());
        assert!(parse_bot_setup_question("```aucteris-setup-question\n{}\n```").is_err());
        assert!(
            parse_bot_setup_question(
                "```aucteris-setup-question\n{\"question\":\"x\",\"role\":\"x\"}\n```"
            )
            .is_err()
        );
        assert!(
            parse_bot_setup_question("```aucteris-setup-question\n{\"question\":42}\n```").is_err()
        );
    }

    #[test]
    fn extracts_question_with_escaped_quotes_as_seen_in_transcript() {
        let text = "```aucteris-setup-question\n{\"question\":\"What personality and tone would you like \\\"kim\\\" to have? (For example: warm and casual, professional and concise, friendly with a bit of humor, or something else.)\"}\n```";
        let (visible, question) = extract_bot_setup_question(text);
        assert!(visible.is_empty());
        assert_eq!(
            question.unwrap().question,
            "What personality and tone would you like \"kim\" to have? (For example: warm and casual, professional and concise, friendly with a bit of humor, or something else.)"
        );
    }

    #[test]
    fn extraction_removes_only_a_valid_structured_question_marker() {
        let (visible, question) = extract_bot_setup_question(
            "Question for you.\n```aucteris-setup-question\n{\"question\":\"What tone?\"}\n```",
        );
        assert_eq!(visible, "Question for you.");
        assert_eq!(question.unwrap().question, "What tone?");

        let malformed = "```aucteris-setup-question\nnope\n```";
        let (visible, question) = extract_bot_setup_question(malformed);
        assert_eq!(visible, malformed);
        assert!(question.is_none());

        let ordinary = "How should I help?";
        let (visible, question) = extract_bot_setup_question(ordinary);
        assert_eq!(visible, ordinary);
        assert!(question.is_none());
    }

    #[test]
    fn rejects_oversized_or_repeated_question_proposals() {
        let oversized = "x".repeat(4097);
        let proposal = format!("```aucteris-setup-question\n{{\"question\":\"{oversized}\"}}\n```");
        assert!(parse_bot_setup_question(&proposal).is_err());

        let repeated = "```aucteris-setup-question\n{\"question\":\"one\"}\n```\n```aucteris-setup-question\n{\"question\":\"two\"}\n```";
        assert!(parse_bot_setup_question(repeated).is_err());
    }
}

#[cfg(test)]
mod personalization_tests {
    use super::compose_prompt;

    #[test]
    fn prompt_includes_only_populated_identity_and_personality_fields() {
        let prompt = compose_prompt(
            "Nova",
            "Research",
            "Curious and rigorous",
            "Concise, structured answers",
            "Verify sources before concluding",
            "Ask before making assumptions",
            &[],
            "Compare two options",
        );
        assert!(prompt.contains("Identity: Nova"));
        assert!(prompt.contains("Mission: Research"));
        assert!(prompt.contains("Personality: Curious and rigorous"));
        assert!(prompt.contains("Response style: Concise, structured answers"));
        assert!(prompt.contains("Working method: Verify sources before concluding"));
        assert!(prompt.contains("Additional instructions: Ask before making assumptions"));
        assert!(prompt.ends_with("User request:\nCompare two options"));
    }

    #[test]
    fn empty_personality_fields_keep_a_minimal_prompt() {
        let prompt = compose_prompt("", "", "", "", "", "", &[], "Hello");
        assert!(prompt.contains("User request:\nHello"));
        assert!(!prompt.contains("Bot profile:"));
    }

    #[test]
    fn prompt_names_assigned_skills_and_workspace_paths() {
        let prompt = compose_prompt("", "", "", "", "", "", &["web-research".into()], "Hello");
        assert!(prompt.contains("web-research"));
        assert!(prompt.contains(".aucteris/skills/web-research/SKILL.md"));
    }
}

pub fn executable_on_path(executable: &str) -> bool {
    resolve_executable(executable).is_some()
}

fn resolve_executable(executable: &str) -> Option<PathBuf> {
    let candidate = PathBuf::from(executable);
    if candidate.components().count() > 1 {
        return candidate.is_file().then_some(candidate);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(executable))
        .find(|candidate| candidate.is_file())
}

/// The memory MCP server config for one workspace. Memory is optional: no
/// binary means no server, never a run failure.
pub(crate) fn memory_server_config(bin: &Path, dir: &Path) -> serde_json::Value {
    serde_json::json!({
        "config": {
            "id": "aucteris-memory",
            "name": "aucteris-memory",
            "enabled": true,
            "transport": "stdio",
            "command": bin.display().to_string(),
            "args": [],
            "url": null,
            "headers": {},
            "env": { "AUCTERIS_MEMORY_DIR": dir.display().to_string() },
            "always_load": true,
        },
        "resolved_headers": {},
        "resolved_env": { "AUCTERIS_MEMORY_DIR": dir.display().to_string() },
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn composio_operations_run_with_a_tokio_reactor_on_a_background_thread() {
        let value = Engine::run_composio(async {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            Ok::<_, anyhow::Error>(42)
        })
        .await
        .unwrap();

        assert_eq!(value, 42);
    }

    #[test]
    fn memory_server_config_carries_command_and_isolated_directory() {
        let config = memory_server_config(
            std::path::Path::new("/opt/bin/aucteris-memory"),
            std::path::Path::new("/tmp/octelis-memory"),
        );
        assert_eq!(config["config"]["command"], "/opt/bin/aucteris-memory");
        assert_eq!(config["config"]["transport"], "stdio");
        assert_eq!(
            config["config"]["env"]["AUCTERIS_MEMORY_DIR"],
            "/tmp/octelis-memory"
        );
    }

    #[test]
    fn permission_levels_never_widen_access() {
        assert!(Engine::requires_approval(SandboxLevel::ReadOnly));
        assert!(Engine::requires_approval(SandboxLevel::WorkspaceWrite));
        assert!(!Engine::requires_approval(SandboxLevel::DangerFullAccess));

        for cli in SUPPORTED.iter() {
            // No runtime proves end-to-end confinement yet, so explicit
            // folders stay inactive at every level.
            assert!(!Engine::folder_grants_apply(SandboxLevel::ReadOnly, cli.id));
            assert!(!Engine::folder_grants_apply(
                SandboxLevel::WorkspaceWrite,
                cli.id
            ));
            assert!(!Engine::folder_grants_apply(
                SandboxLevel::DangerFullAccess,
                cli.id
            ));
        }
    }

    #[test]
    fn attachments_are_canonicalized_deduplicated_and_missing_paths_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("note.txt");
        std::fs::write(&file, "hello").unwrap();
        let missing = dir.path().join("gone.txt");

        let raw = vec![
            file.to_string_lossy().into_owned(),
            file.to_string_lossy().into_owned(),
            missing.to_string_lossy().into_owned(),
            dir.path().to_string_lossy().into_owned(),
        ];
        let paths = canonical_attachments(&raw);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0], file.canonicalize().unwrap().to_string_lossy());
    }
}
