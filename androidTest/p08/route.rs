// Test-only member of vault::p08::tests in a disposable archive.
#[test]
fn p08_route_observer() {
    const ALTERNATE: &str = "fixture-alt";
    let mut local = built_in_album_declarations();
    let remote = local.remove(
        local
            .iter()
            .position(|d| d.service.package == EXPORTER)
            .unwrap(),
    );
    let cap = remote.service.capability.clone();
    let report = |name: &str| RemoteReport {
        device: name.into(),
        services: vec![remote.clone()],
        observed: HashMap::from([(cap.clone(), EXPORTER.into())]),
    };
    for (requested, online) in [(ALTERNATE, true), (MAC, false), (MAC, true)] {
        let choice = Selection {
            capability: cap.clone(),
            package: EXPORTER.into(),
            location: Location::Remote(requested.into()),
        };
        // Put the alternative first, even when no current Mac observation is available.
        let mut mac = report(MAC);
        if !online {
            mac.observed.clear();
        }
        let entries = discover(
            &local,
            &HashMap::new(),
            &[report(ALTERNATE), mac],
            Some(&choice),
        )
        .unwrap();
        let mut chosen = entries.iter().filter(|e| e.selected);
        let entry = chosen.next().unwrap();
        assert!(chosen.next().is_none());
        let alternate = entries
            .iter()
            .find(|entry| entry.declaration.location == Location::Remote(ALTERNATE.into()))
            .unwrap();
        assert_eq!(alternate.actual, Some(true));
        assert_eq!(entry.actual, online.then_some(true));
        assert_eq!(entry.declaration.location, choice.location);
        let Location::Remote(name) = &entry.declaration.location else {
            panic!("unexpected local selection")
        };
        eprintln!(
            "INVENTORY requested={requested} selected={name} actual={:?} alt_actual={:?}",
            entry.actual, alternate.actual
        );
    }
    for scenario in [
        "deny",
        "partial",
        "revoked",
        "changed_target",
        "missing_receipt",
    ] {
        let room = Room::new();
        let root = room.0.join("mac");
        let mut phone = Phone::new(Offer::inspect(true), room.0.join("phone"));
        assert_eq!(phone.offer.executor, MAC);
        let grants = match scenario {
            "deny" => HashMap::new(),
            "partial" => phone.consent(&FILES[..1]),
            _ => phone.consent(&FILES),
        };
        if scenario == "revoked" {
            phone.policy.revoke(&super::grants(FILES[1]).1);
        }
        if scenario == "changed_target" {
            phone.offer.executor = ALTERNATE.into();
        }
        let mut frames = Vec::new();
        let mut observe = |wire: &[u8], first: bool| {
            let data: serde_json::Value = serde_json::from_slice(wire).unwrap();
            let target = data["executor"].as_str().unwrap();
            frames.push((target.to_owned(), first, wire.len()));
            eprintln!("RELAY target={target} submit={first} bytes={}", wire.len());
            assert_eq!(target, MAC);
            invoke(&root, wire, first)
        };
        let first = phone.dispatch(&grants, &mut observe);
        phone.offer.online = false;
        assert_eq!(phone.dispatch(&grants, &mut observe), Reply::Waiting);
        // Reconnect and replay the original decision, without issuing another consent.
        if scenario == "changed_target" {
            phone.offer.online = true;
        } else {
            phone.offer = Offer::inspect(true);
        }
        if scenario == "revoked" {
            phone.policy.grant(super::grants(FILES[1]).1);
        }
        let again = phone.dispatch(&grants, &mut observe);
        let outputs = fs::read_dir(&root)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("out_")
            })
            .count();
        let c = &phone.calls;
        eprintln!("DISPATCH {scenario} first={first:?} offer_after_reconnect={} frames={} files={} material={} submit_body={} control={} submissions={} exports={outputs}",
            phone.offer.executor, frames.len(), c.files.len(), c.payload_bytes, c.wire_bytes, c.query_bytes, c.submissions);
        if scenario == "missing_receipt" {
            assert_eq!(first, Reply::Unknown);
            assert!(matches!(again, Reply::Verified(_)));
            assert_eq!(frames, [(MAC.into(), true, 605), (MAC.into(), false, 109)]);
            assert_eq!(
                (c.submissions, c.probes, c.payload_bytes, outputs),
                (1, 1, 138, 1)
            );
        } else {
            assert_eq!((first, again), (Reply::Denied, Reply::Denied));
            assert!(frames.is_empty() && c.files.is_empty());
            assert_eq!(
                (
                    c.submissions,
                    c.probes,
                    c.payload_bytes,
                    c.wire_bytes,
                    c.query_bytes
                ),
                (0, 0, 0, 0, 0)
            );
            assert!(fs::read_dir(&root).unwrap().next().is_none());
        }
    }
}
