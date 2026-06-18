use harness_bar::codex_hook_installer::{
    codex_hooks_installed, install_bundled_codex_hooks, install_codex_hooks, uninstall_codex_hooks,
    CodexHookInstallOptions,
};

#[test]
fn installs_codex_hooks_from_app_resources_and_preserves_existing_hooks() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let codex_home = temp_dir.path().join(".codex");
    std::fs::create_dir_all(&codex_home).expect("codex home");
    std::fs::write(
        codex_home.join("hooks.json"),
        r#"{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/tmp/existing-hook"
          }
        ]
      }
    ]
  }
}
"#,
    )
    .expect("existing config");

    let result = install_codex_hooks(CodexHookInstallOptions {
        codex_home: codex_home.clone(),
        hook_script: "#!/bin/bash\nexit 0\n",
        enrichment_script: "#!/usr/bin/env python3\nprint('{}')\n",
    })
    .expect("first install succeeds");
    install_codex_hooks(CodexHookInstallOptions {
        codex_home: codex_home.clone(),
        hook_script: "#!/bin/bash\nexit 0\n",
        enrichment_script: "#!/usr/bin/env python3\nprint('{}')\n",
    })
    .expect("second install succeeds");

    let hook_path = codex_home.join("hooks/harness-bar-codex-hook");
    let enrich_path = codex_home.join("hooks/enrich-codex-hook.py");
    assert_eq!(result.config_path, codex_home.join("hooks.json"));
    assert_eq!(result.hook_path, hook_path);
    assert_eq!(result.enrichment_path, enrich_path);
    assert!(hook_path.exists());
    assert!(enrich_path.exists());

    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(codex_home.join("hooks.json")).unwrap())
            .expect("hooks config parses");
    let hooks = config.get("hooks").expect("hooks object");
    let expected_events = [
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "PermissionRequest",
        "Stop",
    ];
    for event in expected_events {
        let groups = hooks
            .get(event)
            .and_then(serde_json::Value::as_array)
            .unwrap_or_else(|| panic!("missing {event} hooks"));
        let harness_handlers = groups
            .iter()
            .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
            .filter(|handler| handler["command"].as_str() == hook_path.to_str());
        assert_eq!(
            harness_handlers.count(),
            1,
            "{event} has one Harness Bar handler"
        );
    }

    let stop_commands: Vec<&str> = hooks["Stop"]
        .as_array()
        .expect("stop groups")
        .iter()
        .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
        .filter_map(|handler| handler["command"].as_str())
        .collect();
    assert!(stop_commands.contains(&"/tmp/existing-hook"));
    assert_eq!(
        stop_commands
            .iter()
            .filter(|command| **command == hook_path.to_str().unwrap())
            .count(),
        1
    );
}

#[test]
fn detects_whether_harness_bar_hooks_are_installed() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let codex_home = temp_dir.path().join(".codex");

    assert!(!codex_hooks_installed(&codex_home).expect("missing home is not installed"));

    install_codex_hooks(CodexHookInstallOptions {
        codex_home: codex_home.clone(),
        hook_script: "#!/bin/bash\nexit 0\n",
        enrichment_script: "#!/usr/bin/env python3\nprint('{}')\n",
    })
    .expect("install succeeds");

    assert!(codex_hooks_installed(&codex_home).expect("installed hooks are detected"));
}

#[test]
fn uninstalls_harness_bar_hooks_and_preserves_user_hooks() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let codex_home = temp_dir.path().join(".codex");
    std::fs::create_dir_all(&codex_home).expect("codex home");
    std::fs::write(
        codex_home.join("hooks.json"),
        r#"{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/tmp/existing-stop-hook"
          }
        ]
      }
    ]
  }
}
"#,
    )
    .expect("existing config");
    let result = install_codex_hooks(CodexHookInstallOptions {
        codex_home: codex_home.clone(),
        hook_script: "#!/bin/bash\nexit 0\n",
        enrichment_script: "#!/usr/bin/env python3\nprint('{}')\n",
    })
    .expect("install succeeds");

    assert!(codex_hooks_installed(&codex_home).expect("installed hooks are detected"));

    let uninstall = uninstall_codex_hooks(&codex_home).expect("uninstall succeeds");

    assert_eq!(uninstall.config_path, codex_home.join("hooks.json"));
    assert_eq!(uninstall.hook_path, result.hook_path);
    assert_eq!(uninstall.enrichment_path, result.enrichment_path);
    assert!(!result.hook_path.exists());
    assert!(!result.enrichment_path.exists());
    assert!(!codex_hooks_installed(&codex_home).expect("hooks are removed"));

    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(codex_home.join("hooks.json")).unwrap())
            .expect("hooks config parses");
    let stop_commands: Vec<&str> = config["hooks"]["Stop"]
        .as_array()
        .expect("stop groups")
        .iter()
        .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
        .filter_map(|handler| handler["command"].as_str())
        .collect();
    assert_eq!(stop_commands, vec!["/tmp/existing-stop-hook"]);
}

#[test]
fn installs_bundled_hook_assets_without_repository_paths() {
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let codex_home = temp_dir.path().join(".codex");

    let result = install_bundled_codex_hooks(codex_home.clone()).expect("install succeeds");

    assert!(codex_hooks_installed(&codex_home).expect("installed hooks are detected"));
    assert!(std::fs::read_to_string(result.hook_path)
        .expect("hook script")
        .contains("127.0.0.1:17382/hooks/codex"));
    assert!(std::fs::read_to_string(result.enrichment_path)
        .expect("enrichment script")
        .contains("harness_bar_host"));
}
