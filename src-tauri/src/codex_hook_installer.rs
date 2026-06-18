use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

const HOOK_FILE_NAME: &str = "harness-bar-codex-hook";
const ENRICHMENT_FILE_NAME: &str = "enrich-codex-hook.py";
const HOOK_CONFIG_FILE_NAME: &str = "hooks.json";
const HOOK_EVENTS: [(&str, Option<&str>); 6] = [
    ("SessionStart", Some(".*")),
    ("UserPromptSubmit", None),
    ("PreToolUse", Some(".*")),
    ("PostToolUse", Some(".*")),
    ("PermissionRequest", Some(".*")),
    ("Stop", None),
];
const BUNDLED_HOOK_SCRIPT: &str = include_str!("../../scripts/harness-bar-codex-hook");
const BUNDLED_ENRICHMENT_SCRIPT: &str = include_str!("../../scripts/enrich-codex-hook.py");

#[derive(Debug, Clone)]
pub struct CodexHookInstallOptions<'a> {
    pub codex_home: PathBuf,
    pub hook_script: &'a str,
    pub enrichment_script: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexHookInstallResult {
    pub config_path: PathBuf,
    pub hook_path: PathBuf,
    pub enrichment_path: PathBuf,
}

pub fn install_codex_hooks(options: CodexHookInstallOptions<'_>) -> Result<CodexHookInstallResult> {
    let hook_dir = options.codex_home.join("hooks");
    let hook_path = hook_dir.join(HOOK_FILE_NAME);
    let enrichment_path = hook_dir.join(ENRICHMENT_FILE_NAME);
    let config_path = options.codex_home.join(HOOK_CONFIG_FILE_NAME);

    fs::create_dir_all(&hook_dir).context("create Codex hook directory")?;
    write_executable(&hook_path, options.hook_script).context("install Codex hook forwarder")?;
    write_executable(&enrichment_path, options.enrichment_script)
        .context("install Codex hook enrichment helper")?;

    let mut config = read_hook_config(&config_path)?;
    merge_harness_bar_hooks(&mut config, &hook_path)?;
    fs::write(&config_path, serde_json::to_string_pretty(&config)? + "\n")
        .context("write Codex hooks config")?;

    Ok(CodexHookInstallResult {
        config_path,
        hook_path,
        enrichment_path,
    })
}

pub fn install_bundled_codex_hooks(codex_home: PathBuf) -> Result<CodexHookInstallResult> {
    install_codex_hooks(CodexHookInstallOptions {
        codex_home,
        hook_script: BUNDLED_HOOK_SCRIPT,
        enrichment_script: BUNDLED_ENRICHMENT_SCRIPT,
    })
}

pub fn uninstall_codex_hooks(codex_home: &Path) -> Result<CodexHookInstallResult> {
    let hook_dir = codex_home.join("hooks");
    let hook_path = hook_dir.join(HOOK_FILE_NAME);
    let enrichment_path = hook_dir.join(ENRICHMENT_FILE_NAME);
    let config_path = codex_home.join(HOOK_CONFIG_FILE_NAME);

    if config_path.exists() {
        let mut config = read_hook_config(&config_path)?;
        remove_harness_bar_hooks(&mut config, &hook_path);
        fs::write(&config_path, serde_json::to_string_pretty(&config)? + "\n")
            .context("write Codex hooks config")?;
    }

    remove_file_if_exists(&hook_path).context("remove Codex hook forwarder")?;
    remove_file_if_exists(&enrichment_path).context("remove Codex hook enrichment helper")?;

    Ok(CodexHookInstallResult {
        config_path,
        hook_path,
        enrichment_path,
    })
}

pub fn default_codex_home() -> Result<PathBuf> {
    if let Some(codex_home) = std::env::var_os("CODEX_HOME") {
        return Ok(PathBuf::from(codex_home));
    }
    let Some(home) = std::env::var_os("HOME") else {
        anyhow::bail!("HOME is not set; cannot locate Codex home");
    };
    Ok(PathBuf::from(home).join(".codex"))
}

pub fn codex_hooks_installed(codex_home: &std::path::Path) -> Result<bool> {
    let hook_path = codex_home.join("hooks").join(HOOK_FILE_NAME);
    let enrichment_path = codex_home.join("hooks").join(ENRICHMENT_FILE_NAME);
    let config_path = codex_home.join(HOOK_CONFIG_FILE_NAME);
    if !hook_path.exists() || !enrichment_path.exists() || !config_path.exists() {
        return Ok(false);
    }

    let config = read_hook_config(&config_path)?;
    let Some(hooks) = config.get("hooks").and_then(Value::as_object) else {
        return Ok(false);
    };
    let hook_command = hook_path.to_string_lossy();

    Ok(HOOK_EVENTS.iter().all(|(event, _)| {
        hooks
            .get(*event)
            .and_then(Value::as_array)
            .is_some_and(|groups| event_has_handler(groups, &hook_command))
    }))
}

fn write_executable(path: &PathBuf, contents: &str) -> Result<()> {
    fs::write(path, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn read_hook_config(config_path: &PathBuf) -> Result<Value> {
    if !config_path.exists() {
        return Ok(json!({}));
    }
    let contents = fs::read_to_string(config_path).context("read existing Codex hooks config")?;
    serde_json::from_str(&contents).context("parse existing Codex hooks config")
}

fn merge_harness_bar_hooks(config: &mut Value, hook_path: &PathBuf) -> Result<()> {
    if !config.is_object() {
        *config = json!({});
    }
    let config_object = config.as_object_mut().expect("object was initialized");
    let hooks = object_entry(config_object, "hooks");
    let hook_command = hook_path.to_string_lossy();

    for (event, matcher) in HOOK_EVENTS {
        let groups = array_entry(hooks, event);
        for group in groups.iter_mut() {
            remove_existing_harness_handler(group, &hook_command);
        }
        groups.retain(|group| {
            group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|handlers| !handlers.is_empty())
        });

        let mut group = json!({
            "hooks": [{
                "type": "command",
                "command": hook_command,
                "timeout": 5,
                "statusMessage": "Update Harness Bar"
            }]
        });
        if let Some(matcher) = matcher {
            group["matcher"] = json!(matcher);
        }
        groups.push(group);
    }

    Ok(())
}

fn remove_harness_bar_hooks(config: &mut Value, hook_path: &PathBuf) {
    let Some(hooks) = config.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let hook_command = hook_path.to_string_lossy();

    for (event, _) in HOOK_EVENTS {
        let Some(groups) = hooks.get_mut(event).and_then(Value::as_array_mut) else {
            continue;
        };
        for group in groups.iter_mut() {
            remove_existing_harness_handler(group, &hook_command);
        }
        groups.retain(|group| {
            group
                .get("hooks")
                .and_then(Value::as_array)
                .is_some_and(|handlers| !handlers.is_empty())
        });
    }

    hooks.retain(|_, value| value.as_array().is_none_or(|groups| !groups.is_empty()));
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn object_entry<'a>(object: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    let value = object.entry(key.to_owned()).or_insert_with(|| json!({}));
    if !value.is_object() {
        *value = json!({});
    }
    value.as_object_mut().expect("object was initialized")
}

fn array_entry<'a>(object: &'a mut Map<String, Value>, key: &str) -> &'a mut Vec<Value> {
    let value = object.entry(key.to_owned()).or_insert_with(|| json!([]));
    if !value.is_array() {
        *value = json!([]);
    }
    value.as_array_mut().expect("array was initialized")
}

fn remove_existing_harness_handler(group: &mut Value, hook_command: &str) {
    let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
        return;
    };
    handlers.retain(|handler| handler.get("command").and_then(Value::as_str) != Some(hook_command));
}

fn event_has_handler(groups: &[Value], hook_command: &str) -> bool {
    groups.iter().any(|group| {
        group
            .get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|handlers| {
                handlers.iter().any(|handler| {
                    handler.get("command").and_then(Value::as_str) == Some(hook_command)
                })
            })
    })
}
