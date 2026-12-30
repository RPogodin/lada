#!/usr/bin/env python3
"""Exercise the documented tools/call sequence in a disposable workspace."""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    root = Path(__file__).resolve().parents[1]
    binary = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "target/debug/edo"
    source = (root / "docs/MCP.md").read_text(encoding="utf-8")
    examples = [json.loads(v) for v in re.findall(r"```json\n(.*?)\n```", source, re.S)]
    calls = [v for v in examples if "name" in v and "arguments" in v]
    assert len(calls) == 11
    with tempfile.TemporaryDirectory(prefix="lada-docs-") as work:
        frames = [
            {"jsonrpc": "2.0", "id": 0, "method": "initialize",
             "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                        "clientInfo": {"name": "lada-docs", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
        ]
        for number, call in enumerate(calls, 1):
            frames.append({"jsonrpc": "2.0", "method": "tools/call",
                           "id": number, "params": call})
        request = "".join(json.dumps(frame) + "\n" for frame in frames)
        run = subprocess.run([binary, "--workspace", work, "mcp"], input=request,
                             check=True, capture_output=True, text=True, timeout=30)
        replies = [json.loads(line) for line in run.stdout.splitlines()]
        assert len(replies) == len(calls) + 1
        replies.sort(key=lambda reply: reply["id"])
        assert [reply["id"] for reply in replies] == list(range(len(calls)+1))
        data = []
        for point, reply in zip(calls, replies[1:]):
            result = reply["result"]
            assert not result.get("isError"), (point["name"], result["content"][0])
            data.append(result["structuredContent"])
        assert data[1]["revision"] == 2 and data[1]["matching_notes"] == 0
        assert data[2]["analysis"]["notes"] == 6 and data[2]["dry_run"]
        assert data[3]["revision"] == 3 and data[3]["matching_notes"] == 6
        assert replies[5]["result"]["content"][1]["type"] == "audio"
        assert data[4]["compare_to"] == "score"
        pair = data[4]["comparison"]
        assert pair["a"]["frames"] + pair["gap_frames"] == pair["b"]["start_frame"]
        assert data[5]["review"]["id"] == ""
        assert data[6]["status"] == "proposed" and len(data[6]["takes"]) == 2
        assert data[7]["revision"] == 3 and data[7]["matching_notes"] == 6
        choices = data[8]["five_notes"]["choices"]
        assert [c["edits"][0]["steps"] for c in choices[:2]] == [
            "0 8:2 . 0,18@83", "0 9:2 . 0,18@83"
        ]
        studio = data[9]
        assert studio["dry_run"] and studio["draft_id"]
        assert studio["analysis"]["notes"] == 6
        drawn = data[10]
        assert drawn["dry_run"] and drawn["draft_id"]
        assert drawn["analysis"]["notes"] == 7
        assert drawn["analysis"]["modulated_notes"] == 1
    print("OK: 11 examples from docs/MCP.md, plus initialize and notifications/initialized")


if __name__ == "__main__":
    main()
