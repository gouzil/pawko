# Link session and local personal-data choice

This is an incomplete, test-only integration step. Existing pairing permits task summaries and control; it does not grant personal-app data transfer. No new wire message, network authorization, receiver bridge or personal business-data sender exists here.

`Link.pairedSession()` returns an opaque, process-local observation of an already paired device connection; `currentPairedSession` rejects a different, closed, revoked or replaced observation. `localOwnerIs` checks only the unlocked local `Engine.user`. Neither method authenticates that the remote device belongs to that user, proves a remote consent, or proves the network is still live before a subsequent I/O. Remote disconnection may not be detected until the Link reader observes it. A host must not use this snapshot alone to transmit data.

`PersonalConsent` holds only an in-memory **local** explicit decision over the local owner, current observed session, target device, app, build, sequence, package digest and selected-input digest. It is available only to trusted Java host code; its boolean is not a UI or an identity proof. It refuses a changed selection and stops reporting approval when the observed session is closed, replaced or its local pairing is revoked. It never sends a frame and it does not represent a remote choice. `personal/shared/src/delivery.rs` remains default-deny and has not been connected to this Java helper.

The first missing prerequisite for positive transfer is an existing, trusted platform identity source capable of establishing the **same authenticated person** at both ends and binding that result to the current paired Link session and its revocation. Device pairing, equal local user strings or a test boolean do not provide this. In addition, each host needs its own explicit per-selection approval, an authorized old-peer-compatible control path with revocation/disconnect serialization and a verified receiver receipt, and a local adapter to the receiving `ExclusiveHost`/Rust `import_handoff` path with independent package verification and local Policy. No cryptographic mechanism or assumed identity provider is introduced here. Until those interfaces are supplied and tested, only the existing default-deny path is permitted and formal dynamic loading stays closed.

## Isolated local reproduction

Run from this isolated branch with a private build directory; do not run against an existing user store. The test chooses an ephemeral `127.0.0.1` port excluding 42615 and 42616, starts two child JVMs with separate synthetic Vault directories and uses pipes only for its test coordinator and temporary pairing invitation. The invitation and generated local test passwords are not printed or committed. Pairing prompts are simulated test decisions; no per-transfer remote consent is assumed.

```sh
mkdir -p build/task-e2583f44172a-java build/task-e2583f44172a-legacy-src build/task-e2583f44172a-legacy-classes
javac --release 11 -encoding UTF-8 -d build/task-e2583f44172a-java core/*.java test/PersonalLinkProbe.java
java -cp build/task-e2583f44172a-java pawko.PersonalLinkProbe
git archive 4c0519f core | tar -x -C build/task-e2583f44172a-legacy-src
javac --release 11 -encoding UTF-8 -d build/task-e2583f44172a-legacy-classes build/task-e2583f44172a-legacy-src/core/*.java test/PersonalLegacyPeer.java
java -cp build/task-e2583f44172a-java pawko.PersonalLinkProbe "$PWD/build/task-e2583f44172a-legacy-classes"
```

The first run uses this branch on both sides; the second uses a read-only `4c0519f` old-protocol source snapshot for the second JVM. Both check real device pairing, a locally selected synthetic metadata record, changed input digest rejection, disconnect/reconnect invalidation and revoke invalidation on the updated side. The local Vault users deliberately differ, demonstrating that device pairing alone does not bind them to one person. The legacy peer cannot record or receive this local selection. Neither run executes Rust handoff, sends any personal-app selection or input to the peer, independently authorizes a receiving view, or establishes a positive personal-data transfer.
