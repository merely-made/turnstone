// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

#![cfg(feature = "native")]
use ostiary::app_admission::AppId;
use castellan_client::custody_client::CustodyClient;

#[tokio::test]
#[ignore = "run scripts/dr_c_receipts.py against the isolated receipt keeper"]
async fn dr_c_graphshell_identity_stays_pending() {
    let mode = std::env::var("DR_C_RECEIPT_MODE").expect("receipt mode");
    match CustodyClient::open(AppId::new("graphshell")).await {
        Err(error) => {
            assert_eq!(mode, "absent");
            assert!(error.is_pending());
        },
        Ok(mut client) => {
            assert_eq!(mode, "locked");
            let status = client.status().await.unwrap();
            assert_eq!(
                status.lock,
                dramatis::view::VaultLockView::Locked
            );
            assert!(status.persona_public_key.is_none());
            assert!(
                !client.roster().await.unwrap().entries.is_empty(),
                "public roster remains readable"
            );
            // A locked custodian gives no identity to build the session keys on.
            let identity = castellan_client::custody_identity::CustodyIdentity::connect("graphshell");
            assert!(
                matches!(identity, Err(error) if error.is_pending()),
                "Graphshell must have no session key"
            );
        },
    }
}
