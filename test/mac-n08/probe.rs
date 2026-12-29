//! One fixed, public, synthetic candidate. No page-provided scopes or identities.
use super::*;
const TITLE: &str = "合成同行人分账";
pub(super) fn check_source(v: &nsh_package::VerifiedPackage, index: usize) {
    assert_eq!(v.app.id, APP);
    assert_eq!(v.app.version, (index + 1).to_string());
    assert_eq!(v.app.build, index as u64 + 1);
    let hash = digest(v.source.as_bytes());
    assert_eq!(
        hash,
        [
            "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
            "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5"
        ][index]
    );
    assert_eq!(
        v.app.name,
        ["Synthetic N08", "Synthetic N08 model revision"][index]
    );
    println!(
        "N08_VERIFIED build={} runtime=0.11.1 source={} now={} host_only=open,update",
        index + 1,
        hash,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    );
}

pub(super) fn installation(
    base: &Path,
    root: &PublicKey,
    caps: &Option<Value>,
    packages: &[Vec<u8>; 2],
    fresh: bool,
) -> Shared {
    let mut trust = nsh_package::TrustStore::new();
    trust.add_root(root.clone());
    for (index, package) in packages.iter().enumerate() {
        let checked = verify(&trust, package, "", APP, &HostProfile::new("0.11.1"), caps)
            .expect("candidate denied before AppView");
        check_source(&checked, index);
    }
    println!(
        "N08_PACKAGES v1={} v2={}",
        digest(&packages[0]),
        digest(&packages[1])
    );
    let step = std::env::var("N08_STEP").unwrap();
    assert_eq!(fresh, step != "first");
    if !fresh {
        return initialize(base, root, caps, packages, false);
    }
    assert!(matches!(step.as_str(), "upgrade" | "reopen"));
    let mut host = ExclusiveHost::acquire(base, "alice", "isolated").unwrap();
    host.recover().unwrap();
    if step == "upgrade" {
        activate(
            &mut host,
            root,
            caps,
            base,
            &packages[1],
            "upgrade",
            Some(&packages[0]),
        );
    }
    Shared {
        h: host,
        tickets: None,
        old: None,
        live: 0,
        pending: None,
        armed: false,
        calls: vec![],
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn n08_rename() -> bool {
    LIVE.with(|v| {
        let live = v.borrow();
        let live = live.as_ref().unwrap();
        let mut s = live.shared.lock().unwrap();
        let Shared { h, tickets, .. } = &mut *s;
        let t = tickets.as_ref().unwrap();
        let original = h.execute(|x| x.open_draft(&t.read, APP)).unwrap().unwrap();
        assert_ne!(original.0, TITLE);
        h.execute(|x| x.rename_draft(&t.write, APP, TITLE)).unwrap();
        let after = h.execute(|x| x.open_draft(&t.read, APP)).unwrap().unwrap();
        assert_eq!(after, (TITLE.into(), original.1, original.2));
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn n08_check(phase: u32) -> bool {
    LIVE.with(|v| {
        let live = v.borrow();
        let live = live.as_ref().unwrap();
        let mut s = live.shared.lock().unwrap();
        if s.calls.is_empty() {
            return false;
        }
        let (method, expected, amounts, n) = match phase {
            0 => (
                "pawko.split.open",
                json!([10, 10, 10]),
                json!([10000, 10000, 10000]),
                0,
            ),
            1 => (
                "pawko.split.update",
                json!([9, 10, 10]),
                json!([9310, 10345, 10345]),
                1,
            ),
            2 => (
                "pawko.split.open",
                json!([9, 10, 10]),
                json!([9310, 10345, 10345]),
                2,
            ),
            3 => (
                "pawko.split.update",
                json!([8, 8, 8]),
                json!([10000, 10000, 10000]),
                3,
            ),
            4 => (
                "pawko.split.open",
                json!([8, 8, 8]),
                json!([10000, 10000, 10000]),
                3,
            ),
            _ => return false,
        };
        let Some((name, answer)) = s.calls.last() else {
            return false;
        };
        if name != method {
            return false;
        }
        let expected_inputs = json!({"total":30000,"ids":IDS,"weights":expected});
        assert_eq!(answer["inputs"], expected_inputs);
        assert_eq!(answer["amounts"], amounts);
        assert_eq!(
            s.calls.len(),
            if method == "pawko.split.update" { 2 } else { 1 }
        );
        assert_eq!(count(&live.base), n);
        let Shared { h, tickets, .. } = &mut *s;
        let t = tickets.as_ref().unwrap();
        let saved = h.execute(|x| x.open_draft(&t.read, APP)).unwrap();
        if phase == 0 {
            assert!(saved.is_none());
        } else {
            let (title, _, raw) = saved.unwrap();
            if phase >= 2 {
                assert_eq!(title, TITLE);
            }
            assert_eq!(
                serde_json::from_str::<Value>(&raw).unwrap(),
                expected_inputs
            );
        }
        println!(
            "N08_READBACK phase={phase} weights={expected} amounts={amounts} total=30000 writes={n}"
        );
        true
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn n08_read_title(out: *mut u8, cap: usize) -> usize {
    if out.is_null() {
        return 0;
    }
    LIVE.with(|v| {
        let live = v.borrow();
        let mut s = live.as_ref().unwrap().shared.lock().unwrap();
        let Shared { h, tickets, .. } = &mut *s;
        let t = tickets.as_ref().unwrap();
        let Some((name, _, _)) = h.execute(|x| x.open_draft(&t.read, APP)).unwrap() else {
            return 0;
        };
        if name.len() > cap {
            return 0;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(name.as_ptr(), out, name.len());
        }
        name.len()
    })
}
