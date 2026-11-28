use aucteris_harness::protocol::{
    AdapterError, PermissionChoice, PermissionDecision, PermissionKind, PermissionRequest,
    RuntimeCapabilities, RuntimeEvent, SandboxLevel, Scope, SessionIdentity, SessionRequest,
    ToolCall, ToolEvent,
};

#[test]
fn desktop_permission_and_sandbox_wire_values_remain_compatible() {
    assert_eq!(
        serde_json::to_value(SandboxLevel::ReadOnly).unwrap(),
        serde_json::json!("read-only")
    );
    assert_eq!(
        serde_json::to_value(SandboxLevel::WorkspaceWrite).unwrap(),
        serde_json::json!("workspace-write")
    );
    assert_eq!(
        serde_json::to_value(SandboxLevel::DangerFullAccess).unwrap(),
        serde_json::json!("danger-full-access")
    );

    let choices = [
        (
            PermissionChoice::Allow,
            serde_json::json!({"type": "allow"}),
        ),
        (
            PermissionChoice::AllowAlways {
                scope: Scope::Pattern("src/**".into()),
            },
            serde_json::json!({"type": "allowAlways", "scope": {"pattern": "src/**"}}),
        ),
        (PermissionChoice::Deny, serde_json::json!({"type": "deny"})),
    ];
    for (choice, expected) in choices {
        let encoded = serde_json::to_value(&choice).unwrap();
        assert_eq!(encoded, expected);
        assert_eq!(
            serde_json::from_value::<PermissionChoice>(encoded).unwrap(),
            choice
        );
    }

    assert_eq!(
        serde_json::to_value(PermissionKind::FileWrite {
            path: "src/main.rs".into(),
        })
        .unwrap(),
        serde_json::json!({"kind": "fileWrite", "path": "src/main.rs"})
    );
}

#[test]
fn session_request_serialization_keeps_desktop_field_names_and_defaults() {
    let request = SessionRequest {
        prompt: "Update the parser".into(),
        runtime: "claude-code".into(),
        model: Some("sonnet".into()),
        cwd: "/workspace/project".into(),
        sandbox: SandboxLevel::WorkspaceWrite,
        auto_approve: false,
        resume: Some("session-42".into()),
        allowed_folders: vec!["/workspace/shared".into()],
        ..Default::default()
    };
    let encoded = serde_json::to_value(&request).unwrap();
    assert_eq!(encoded["runtime"], "claude-code");
    assert_eq!(encoded["cwd"], "/workspace/project");
    assert_eq!(encoded["sandbox"], "workspace-write");
    assert_eq!(encoded["autoApprove"], false);
    assert_eq!(encoded["resume"], "session-42");
    assert_eq!(encoded["allowedFolders"][0], "/workspace/shared");
    assert_eq!(
        serde_json::from_value::<SessionRequest>(encoded).unwrap(),
        request
    );
}

#[test]
fn session_events_permissions_and_tool_events_have_stable_shapes() {
    let event = RuntimeEvent::Tool {
        event: ToolEvent::Call {
            id: "tool-7".into(),
            call: ToolCall::Exec {
                command: "cargo test".into(),
            },
        },
    };
    let value = serde_json::to_value(event).unwrap();
    assert_eq!(value["type"], "tool");
    assert_eq!(value["event"]["type"], "call");
    assert_eq!(value["event"]["id"], "tool-7");
    assert_eq!(
        value["event"]["call"],
        serde_json::json!({"kind": "exec", "command": "cargo test"})
    );

    let permission = PermissionRequest {
        request_id: "permission-1".into(),
        kind: PermissionKind::FileWrite {
            path: "src/main.rs".into(),
        },
        summary: "Write source file".into(),
        choices: vec![PermissionChoice::Allow, PermissionChoice::Deny],
        tool_call_id: Some("tool-7".into()),
    };
    let decision = PermissionDecision {
        request_id: permission.request_id.clone(),
        choice: PermissionChoice::Deny,
    };
    assert_eq!(
        serde_json::from_value::<PermissionRequest>(serde_json::to_value(&permission).unwrap())
            .unwrap(),
        permission
    );
    assert_eq!(
        serde_json::from_value::<PermissionDecision>(serde_json::to_value(&decision).unwrap())
            .unwrap(),
        decision
    );
}

#[test]
fn identity_capabilities_and_adapter_errors_round_trip() {
    let identity = SessionIdentity {
        runtime: "codex".into(),
        session_id: "thread-1".into(),
    };
    let capabilities = RuntimeCapabilities {
        resume: true,
        interrupt: true,
        steering: false,
        permissions: true,
    };
    let error = AdapterError::Protocol {
        message: "invalid event".into(),
    };
    for (value, encoded) in [
        (serde_json::to_value(&identity).unwrap(), "sessionId"),
        (serde_json::to_value(&capabilities).unwrap(), "resume"),
        (serde_json::to_value(&error).unwrap(), "kind"),
    ] {
        assert!(
            value.get(encoded).is_some(),
            "expected {encoded} in {value}"
        );
    }
    assert_eq!(
        serde_json::from_value::<SessionIdentity>(serde_json::to_value(&identity).unwrap())
            .unwrap(),
        identity
    );
    assert_eq!(
        serde_json::from_value::<RuntimeCapabilities>(serde_json::to_value(&capabilities).unwrap())
            .unwrap(),
        capabilities
    );
    assert_eq!(
        serde_json::from_value::<AdapterError>(serde_json::to_value(&error).unwrap()).unwrap(),
        error
    );
}
