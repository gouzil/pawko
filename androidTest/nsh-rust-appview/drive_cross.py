from window_driver import control, events, mode, region, slider, ui, wait_for

saved = ("成人A 69.23", "成人B 115.39", "儿童 115.38")
wait_for("CROSS_HEALTHY build=1")
slider(ui("COMMIT", "成人A 100.00"), "成人A", 430)
wait_for("count=1 weights=[6,10,10] amounts=[6923,11539,11538]")
before = ui("COMMIT", *saved)
slider(before, "成人A", 200)
wait_for("CROSS_1_REAL_UPDATE_HELD")
pending = ui("COMMIT", *saved)
assert region(pending, "成人A weight")[0] < region(before, "成人A weight")[0]
slider(pending, "成人B", 500)
buffered = ui("COMMIT", *saved)
assert region(buffered, "成人B weight")[0] < region(pending, "成人B weight")[0]
print("OLD_PAGE_PENDING_SECOND_THUMB_MOVED", flush=True)
control("COMMIT")
wait_for("CROSS_2_V2_COMMITTED_OLD_CALL_PENDING mode=" + mode)
still_pending = ui("RELEASE", *saved)
assert "Update denied" not in [node.get("text") for node in still_pending.iter("node")]
control("RELEASE")
wait_for("CROSS_4_DUPLICATE_OLD_LEASE_DENIED_V2_ATTEMPTS_ZERO")
rejected = ui("CLOSE", "Update denied", *saved)
for person in ("成人A", "成人B"):
    assert region(rejected, person + " weight") == region(before, person + " weight")
control("CLOSE")
wait_for("CROSS_5_OLD_COMPONENT_DESTROYED_NO_REPLAY")
assert not any(node.get("text") in saved for node in ui("MOUNT").iter("node"))
control("MOUNT")
wait_for("CROSS_HEALTHY build=2")
new = ui("DONE", "Ready", *saved)
slider(new, "成人A", 280)
wait_for("CROSS_8_V2_UPDATED_ONCE_READBACK")
ui("DONE", "成人A 50.00", "成人B 125.00", "儿童 125.00")
rows = events()
expected = ["CROSS_HEALTHY build=1", "CROSS_1_", "CROSS_2_", "CROSS_3_", "CROSS_4_",
            "CROSS_5_", "CROSS_6_", "CROSS_HEALTHY build=2", "CROSS_8_"]
positions = []
for marker in expected:
    hits = [idx for idx, row in enumerate(rows) if marker in row]
    assert len(hits) == 1, marker
    positions.extend(hits)
assert positions == sorted(positions)
reason = "stale or denied" if mode == "upgrade-revoke" else "view version changed"
assert f"reason={reason} late_writes=0" in rows[positions[3]]
assert sum("count=1 weights=[4,10,10] amounts=[5000,12500,12500]" in row
           for row in rows[positions[-2]:positions[-1]]) == 1
opens = [idx for idx, row in enumerate(rows) if "CROSS_7_V2_OPEN_INHERITED" in row]
assert len(opens) == 1 and positions[6] < opens[0] < positions[-1]
assert sum("SYNTHETIC_UPDATE_READBACK" in row for row in rows) == 2
assert sum("SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY" in row for row in rows) == 2
for row in rows:
    if "CROSS_" in row or "SYNTHETIC_UPDATE_READBACK" in row:
        print(row.split(" run=")[0])
print("INFLIGHT_SAME_PROCESS_SIGNED_UPGRADE_OK", mode)
