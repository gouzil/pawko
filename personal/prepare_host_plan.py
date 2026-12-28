"""Recreate a synthetic host-plan candidate from retained model responses; never run it."""
import argparse
import json
from pathlib import Path

from plan_host_compile import compile_host_plan
from plan_probe import TRAVEL, REVISION, check_travel, validate_id


def prepare(record: Path, output: Path):
    turns = json.loads(record.read_text())
    if len(turns) != 2:
        raise ValueError("expected two model responses")
    plans = []
    for index, turn in enumerate(turns):
        messages = turn["messages"]
        if turn["finish_reason"] != "stop" or not any(m["role"] == "user" and m["content"] == (TRAVEL if index == 0 else REVISION) for m in messages):
            raise ValueError("missing completed requested turn")
        plan = check_travel(validate_id(json.loads(turn["raw"])), bool(index))
        if plan != turn["plan"] or turn["error"] is not None:
            raise ValueError("raw response and recorded validated plan differ")
        plans.append(plan)
    history=turns[1]["messages"]
    first={"role":"assistant","content":turns[0]["raw"]}
    revision={"role":"user","content":REVISION}
    if not any(history[i:i+2]==[first,revision] for i in range(len(history)-1)):
        raise ValueError("revision does not follow the accepted first model response")
    if [p["id"] for p in plans[0]["members"]] != [p["id"] for p in plans[1]["members"]]:
        raise ValueError("revision changed member ids")
    output.mkdir(mode=0o700, parents=True, exist_ok=False)
    for index, plan in enumerate(plans, 1):
        directory = output / f"source-{index}"
        directory.mkdir()
        (directory / "App.tsx").write_text(compile_host_plan(plan))
        (directory / "tsconfig.json").write_text('{"extends":"./.nsh/tsconfig.json","include":["**/*.ts","**/*.tsx"]}')
        manifest = {"name":"Pawko host split test", "id":"com.example.pawko.planexperiment", "version":"1.0.0", "build":index, "entry":"App.tsx", "capabilities":{"host":["pawko.split.open", "pawko.split.update"]}}
        (directory / "nsh.json").write_text(json.dumps(manifest))


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("record", type=Path)
    parser.add_argument("output", type=Path)
    args=parser.parse_args()
    prepare(args.record, args.output)
