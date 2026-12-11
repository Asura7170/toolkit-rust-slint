#![cfg(windows)]

use toolkit::llm::{CredentialStore, WindowsCredentials};

#[test]
fn the_api_key_round_trips_through_the_windows_credential_manager() {
    let target = format!("Toolkit/test-{}-{}", std::process::id(), line!());
    let store = WindowsCredentials::with_target(&target);

    store.delete().expect("clear a stale test credential");
    store.set("sk-round-trip").expect("write the credential");
    assert_eq!(
        store.get().expect("read the credential").as_deref(),
        Some("sk-round-trip")
    );

    store.delete().expect("delete the credential");
    assert_eq!(store.get().expect("read after delete"), None);
}
