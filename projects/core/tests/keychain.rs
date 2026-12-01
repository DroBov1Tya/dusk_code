//! A core started over a folder of a test, as every integration test and eval starts one,
//! never reaches the system keychain: its keys stay in its config file and the login
//! keychain gains no item. On macOS the items are counted before and after, by name only.

use dusk_core::app::{Paths, start_hub};
use dusk_protocol::client::Hello;

/// How many items of a `duskcode` service the login keychain has; `None` off macOS or when
/// the `security` tool cannot list them, and the count is then not compared. It reads only
/// the items' attributes, never a secret.
fn duskcode_items() -> Option<usize> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let output = std::process::Command::new("/usr/bin/security")
        .arg("dump-keychain")
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(
        text.lines()
            .filter(|line| line.contains("\"svce\"<blob>=\"duskcode"))
            .count(),
    )
}

#[tokio::test]
async fn a_core_of_a_test_folder_keeps_its_keys_out_of_the_keychain() {
    let before = duskcode_items();
    let root = std::env::temp_dir().join(format!("dusk-keychain-{}", std::process::id()));
    let config = root.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let file = config.join("config.yml");
    std::fs::write(
        &file,
        "providers:\n  guard:\n    kind: openai_compatible\n    base_url: 'http://127.0.0.1:9/v1'\n    api_key: 'sk-guard'\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let paths = Paths::new(&config, root.join("work"));
    let hub = start_hub(paths, Some(root.join("state.db"))).await.unwrap();
    let client = hub
        .attach(Hello::new("test"), dusk_core::client::Scope::full())
        .unwrap();

    let info = client.catalog().secrets().await.unwrap();
    assert!(!info.keychain, "a test folder was given the keychain");
    assert!(
        client
            .settings()
            .set_secret(dusk_protocol::config::HUGGINGFACE, "hf_guard")
            .await
            .is_err(),
        "a secret was kept without a keychain"
    );
    // Without a keychain the key is not moved out of the file.
    assert!(std::fs::read_to_string(&file).unwrap().contains("sk-guard"));

    hub.stop("test over");
    if let (Some(before), Some(after)) = (before, duskcode_items()) {
        assert!(
            after <= before,
            "the login keychain gained duskcode items: {before} before, {after} after"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
