use super::*;
use pawko_personal_shared::experimental_activation::{UpgradeAuthority, handoff_experimental};
use std::time::Instant;

const FIRST: &str = "n01-create";
const CONVERSATION: &str = "main-conversation";

impl UpgradeAuthority for HeadFiles {
    fn approved_upgrade(&self, _: (u64, [u8; 32]), _: &str) -> Result<Vec<u8>, String> {
        panic!("a base-less request must not ask for an upgrade approval");
    }
}

fn assert_no_publication(db: &Connection, trust: &TrustInput<'_>) {
    for table in [
        "drafts",
        "candidates",
        "current_versions",
        "activations",
        "recovery_intents",
        "startup_attempts",
        "experimental_attempts",
        "experimental_activations",
        "experimental_handoffs",
    ] {
        if table_exists(db, table) {
            assert_eq!(
                db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0,
                "{table}"
            );
        }
    }
    let mut store = open_store(trust.directory, StoreAccess::Existing).unwrap();
    store.add_root(trust.root.clone());
    assert_eq!(store.accepted_build(APP), None);
}

pub(super) fn run() {
    let job = job_path();
    fs::create_dir(&job).unwrap();
    fs::create_dir(job.join("public")).unwrap();
    let sc = Scenario {
        install: job.join("install"),
        head: job.join("head"),
    };
    fs::create_dir(&sc.install).unwrap();
    let state = sc.install.join("state.sqlite");
    drop(Service::initialize(&state, USER, DEVICE).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(sc.install.join("authority.lock"))
        .unwrap();
    let db = open_read_only(&state);
    let request_count = || {
        db.query_row("SELECT count(*) FROM requests", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(request_count(), 0);

    let root = SecretKey::generate().unwrap();
    let release = SecretKey::generate().unwrap();
    let public = root.public();
    let directory = sc.install.join("trust");
    let trust = TrustInput {
        directory: &directory,
        root: &public,
        approved: &None,
        runtime: "0.11.1",
    };
    let request = ConversationRequest {
        prompt: live::CREATE.into(),
        base: None,
    };

    let mut host = open_host(&sc.install);
    let queue = issue(&mut host, "conversation.queue", CONVERSATION, FIRST);
    let open = issue(&mut host, "version.open", CONVERSATION, FIRST);
    let start = Instant::now();
    let error =
        conversation::enqueue(&mut host, &queue, &open, APP, FIRST, &request, &trust).unwrap_err();
    assert_eq!(error, "trust state missing");
    assert_eq!(request_count(), 0);
    println!(
        "FIRST_BLANK_QUEUE pid={} wall_ms={} error={error:?} requests=0",
        std::process::id(),
        start.elapsed().as_millis()
    );
    drop(host);

    // Persist an official, initially empty revocation list without accepting any package.
    let start = Instant::now();
    let mut store = open_store(&directory, StoreAccess::AuthorizedFirstInitialization).unwrap();
    store.add_root(public.clone());
    assert_eq!(
        store
            .update_revocations(nsh_package::revoke(&root, 1, &[], &[]))
            .unwrap(),
        1
    );
    drop(store);
    assert_no_publication(&db, &trust);
    assert_eq!(request_count(), 0);
    fs::write(job.join("public/root.pub"), public.to_base64()).unwrap();
    println!(
        "FIRST_TRUST wall_ms={} root_sha256={} revocations=1 accepted_builds=0",
        start.elapsed().as_millis(),
        hash(public.to_base64().as_bytes())
    );

    let mut host = open_host(&sc.install);
    let queue = issue(&mut host, "conversation.queue", CONVERSATION, FIRST);
    let open = issue(&mut host, "version.open", CONVERSATION, FIRST);
    let read = issue(&mut host, "conversation.read", CONVERSATION, FIRST);
    let generate = issue(&mut host, "conversation.generate", CONVERSATION, FIRST);
    let start = Instant::now();
    assert!(conversation::enqueue(&mut host, &queue, &open, APP, FIRST, &request, &trust).unwrap());
    assert!(
        !conversation::enqueue(&mut host, &queue, &open, APP, FIRST, &request, &trust).unwrap()
    );
    let row = conversation::open(&mut host, &read, APP, FIRST)
        .unwrap()
        .unwrap();
    assert_eq!(row.request, request);
    assert_eq!(row.status, "chat_pending");
    let request_digest: String = db
        .query_row(
            "SELECT digest FROM requests WHERE request=?1",
            [FIRST],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(request_count(), 1);
    println!(
        "FIRST_QUEUE id={FIRST} request_sha256={request_digest} wall_ms={} accepted=1 duplicate=0 base=none",
        start.elapsed().as_millis()
    );
    let start = Instant::now();
    assert!(
        conversation::claim(&mut host, &generate, &open, APP, FIRST, &trust, |claimed| {
            assert_eq!(*claimed, request);
            println!(
                "FIRST_MODEL_DISPATCH id={FIRST} claim_to_callback_ms={}",
                start.elapsed().as_millis()
            );
            live::generate(&job, "create", claimed, None).map(|_| ())
        })
        .unwrap()
    );
    assert!(
        !conversation::claim(&mut host, &generate, &open, APP, FIRST, &trust, |_| {
            panic!("duplicate model dispatch")
        })
        .unwrap()
    );
    let row = conversation::open(&mut host, &read, APP, FIRST)
        .unwrap()
        .unwrap();
    assert_eq!(row.status, "chat_claimed");
    assert_eq!(row.request, request);
    drop(host);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &release.public(),
        &[APP.into()],
        now - 60,
        now + 3600,
    );
    live::sign_candidate(&job, "create", 1, &release, &cert, &public);
    println!(
        "FIRST_CERT signed_app={APP} not_before={} not_after={} keys_persisted=0",
        now - 60,
        now + 3600
    );
    drop(release);
    drop(root);

    for mode in [
        "first-default",
        "first-preview",
        "first-approval",
        "first-reopen",
    ] {
        live::phase(mode, &sc, "FIRST_REVIEW");
        assert_no_publication(&db, &trust);
        assert!(!sc.head.exists());
    }
    assert_eq!(request_count(), 1);
    println!(
        "FIRST_CONVERSATION_COMPLETE request={FIRST} queued=1 dispatched=1 signed=1 candidate=0 approval=0 activation=0 startup=0 draft_writes=0"
    );
}

pub(super) fn review(mode: &str) {
    let dir = job_path().join("public");
    let root =
        PublicKey::from_base64(fs::read_to_string(dir.join("root.pub")).unwrap().trim()).unwrap();
    let approved =
        Some(serde_json::from_slice(&fs::read(dir.join("capabilities.json")).unwrap()).unwrap());
    let package = fs::read(dir.join("v1.nshpkg")).unwrap();
    let package_digest = hash(&package);
    let install = PathBuf::from(env::var_os("PAWKO_ACT_DIR").unwrap());
    let db = open_read_only(&install.join("state.sqlite"));
    let trust = TrustInput {
        directory: &install.join("trust"),
        root: &root,
        approved: &approved,
        runtime: "0.11.1",
    };
    let head = HeadFiles::new(
        PathBuf::from(env::var_os("PAWKO_ACT_HEAD").unwrap()),
        USER.into(),
        DEVICE.into(),
        installation_slot(&install, &root),
    );
    let mut host = open_host(&install);
    let read = issue(&mut host, "conversation.read", CONVERSATION, FIRST);
    let row = conversation::open(&mut host, &read, APP, FIRST)
        .unwrap()
        .unwrap();
    assert_eq!(row.status, "chat_claimed");
    assert!(row.request.base.is_none());
    let preview = issue(&mut host, "version.preview", CONVERSATION, FIRST);
    let (error, expected) = match mode {
        "first-default" => (
            host.execute(|s| {
                s.preview_candidate(&preview, APP, FIRST, &package, &package_digest, &trust)
            })
            .unwrap_err(),
            "conversation build authority unavailable",
        ),
        "first-preview" => (
            host.preview_experimental(
                &preview,
                APP,
                FIRST,
                &package,
                &package_digest,
                &trust,
                &head,
            )
            .unwrap_err(),
            "protected head unavailable",
        ),
        "first-approval" => {
            let queue = issue(&mut host, "conversation.queue", CONVERSATION, FIRST);
            let generate = issue(&mut host, "conversation.generate", CONVERSATION, FIRST);
            let open = issue(&mut host, "version.open", CONVERSATION, FIRST);
            let enable = issue(&mut host, "version.enable", CONVERSATION, FIRST);
            (
                handoff_experimental(
                    &mut host,
                    &queue,
                    &generate,
                    &open,
                    &preview,
                    &enable,
                    APP,
                    FIRST,
                    &row.request,
                    &package,
                    &package_digest,
                    &trust,
                    &head,
                )
                .unwrap_err(),
                "upgrade base missing",
            )
        }
        "first-reopen" => {
            let open = issue(&mut host, "version.open", CONVERSATION, FIRST);
            let start = issue(&mut host, "version.start", CONVERSATION, FIRST);
            assert!(
                host.execute(|s| s.reopen_version(&open, APP, "", &trust))
                    .unwrap()
                    .is_none()
            );
            (
                host.begin_start_experimental(
                    &start,
                    &open,
                    APP,
                    &package_digest,
                    mode,
                    &trust,
                    &head,
                )
                .err()
                .expect("page start without a current version"),
                "no current version",
            )
        }
        _ => panic!("unexpected review mode {mode}"),
    };
    assert_eq!(error, expected);
    assert_eq!(
        host.execute(|_| Ok(())).unwrap_err(),
        "host recovery required"
    );
    assert_no_publication(&db, &trust);
    println!(
        "FIRST_REVIEW mode={mode} pid={} request={FIRST} package_sha256={package_digest} error={error:?}",
        std::process::id()
    );
}
