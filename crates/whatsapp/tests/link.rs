//! Needs the network and WhatsApp's servers, so it only runs when asked:
//! `cargo test -p envoy-whatsapp --features link --test link -- --ignored`.
#![cfg(feature = "link")]

use std::sync::Arc;
use std::time::Duration;

use envoy_whatsapp::{Link, LinkState, Store};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "talks to WhatsApp"]
async fn a_new_link_gets_a_code_to_scan_and_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let link = Link::new(dir.path(), store.clone(), || {});
    link.connect().await.unwrap();
    let mut status = link.status().unwrap();
    for _ in 0..60 {
        if status.state == LinkState::Pairing {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        status = link.status().unwrap();
    }
    assert_eq!(status.state, LinkState::Pairing, "{:?}", status.message);
    let code = status.code.expect("a code to draw");
    assert!(code.len() > 20 && code.iter().all(|row| row.len() == code.len()));
    assert!(!status.linked);

    link.unlink().await.unwrap();
    assert_eq!(link.status().unwrap().state, LinkState::Off);
    assert!(!dir.path().join("whatsapp-session.db").exists());
}
