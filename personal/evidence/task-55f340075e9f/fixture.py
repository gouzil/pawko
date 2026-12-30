"""Replay fixed validated model plans, with explicit N02 test layout and defaults."""
import json
from pathlib import Path
import subprocess
import sys

personal = Path(sys.argv[1])
out = Path(sys.argv[2])
sys.path.insert(0, str(personal))
from plan_probe import check_travel, validate_id  # noqa: E402

records = personal / "evidence" / "task-d4c94dd59161" / "observed"
out.mkdir(mode=0o755)
for build, turn in enumerate(("create", "revision"), 1):
    record = json.loads((records / f"run3-{turn}.json").read_text())
    plan = check_travel(validate_id(record["raw_plan"]), build == 2)
    assert plan == record["plan"]
    assert [member["id"] for member in plan["members"]] == ["adult1", "adult2", "child"]
    # Distinguish the actual 300.00 keyboard entry from this synthetic package default.
    plan["total_cents"] = 28000
    if build == 2:
        total, adult_a, adult_b, child = plan["layout"]
        assert [node["index"] for node in (adult_a, adult_b, child)] == [0, 1, 2]
        plan["layout"] = [total, child, adult_a, adult_b]
    print(f"PLAN build={build} provenance=fixed_model_with_test_edits {json.dumps(plan, ensure_ascii=False)}", flush=True)
    subprocess.run(
        [sys.executable, "-B", str(personal / "compile_chat_plan.py"), "--output",
         str(out / f"source-{build}"), "--app", "com.example.chat-split",
         "--build", str(build), "--travel"],
        input=json.dumps(plan), text=True, check=True,
    )
