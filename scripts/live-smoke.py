#!/usr/bin/env python3
"""macOS QA. Duplex integration against a muted native AudioQueue in a
disposable workspace. Run only on a host permitting local Unix sockets."""
from array import array
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import wave


def rpc(process, method, **kwargs):
    message = {"id": 1, "method": method, "args": kwargs}
    process.stdin.write(json.dumps(message).encode() + b"\n")
    process.stdin.flush()
    reply = json.loads(process.stdout.readline())
    assert "error" not in reply, reply.get("error")
    return reply["value"]


def mcp(process, seq, method, params):
    message = {"jsonrpc": "2.0", "id": seq, "method": method, "params": params}
    process.stdin.write(json.dumps(message).encode() + b"\n")
    process.stdin.flush()
    reply = json.loads(process.stdout.readline())
    assert reply["id"] == seq
    assert "error" not in reply
    result = reply["result"]
    assert not result.get("isError"), result["content"][0]["text"]
    return result.get("structuredContent", result)


def speed(host, editor):
    with subprocess.Popen(editor + ["mcp", "--review-only"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as client:
        try:
            seq = 0

            def call(action, **options):
                nonlocal seq
                seq += 1
                return mcp(client, seq, "tools/call", {"name": "sound_live",
                           "arguments": dict(action=action, **options)})
            mcp(client, 0, "initialize", {"protocolVersion": "2025-11-25",
                "clientInfo": {"name": "Lada PCM test", "version": "1"}, "capabilities": {}})
            session = call("offer")
            assert session["state"] == "pending"
            key = session["id"]
            rpc(host, "duplexStart", id=key)
            for _ in range(30):
                state = call("status", id=key)
                if state["state"] == "open":
                    break
                time.sleep(.015)
            assert state["state"] == "open"
            elapsed, gaps = [], 0
            payload = base64.b64encode(bytes(1024)).decode("ascii")
            for _ in range(180):
                before = time.monotonic_ns()
                report = call("exchange", id=key, read_blocks=1, send_pcm16=payload)
                elapsed.append((time.monotonic_ns() - before) / 1e6)
                assert report["accepted_blocks"] == 1
                gaps += report["capture_dropped"]
                time.sleep(.0053)
            assert gaps == 0
            elapsed.sort()
            print("Local exchange round trip, ms, 180 requests, median/p95/max",
                  *(round(elapsed[n], 3) for n in (90, 171, -1)), flush=True)
            assert call("close", id=key)["state"] == "closed"
        finally:
            client.stdin.close()
            client.wait(timeout=5)


def capture(host, editor, work):
    script = Path(__file__).with_name("sound-duplex.py")
    source = work / "Оригинал.wav"
    output = work / "Поток.wav"
    subprocess.run(editor + ["export", source], check=True, stdout=subprocess.DEVNULL)
    command = [sys.executable, "-I", script, "--binary", editor[0], *editor[1:],
               "--live", "4", "--output", output, "--return-wav", source]
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as pump:
        try:
            message = pump.stderr.readline().decode()
            offers = rpc(host, "duplexInfo")["pending"]
            assert len(offers) == 1 and offers[0]["name"] == "Lada Live", (message, offers)
            key = offers[0]["id"]
            assert key[:6].upper() in message
            rpc(host, "duplexStart", id=key)
            assert "установлено" in pump.stderr.readline().decode()
            recording = rpc(host, "duplexRecord", action="start", id=key)
            assert recording["active"]["recording"]["tag"] > 0
            peak = [0., 0.]
            played = False
            t0 = time.monotonic()
            while pump.poll() is None and time.monotonic() - t0 < 12:
                status = rpc(host, "duplexInfo")["active"]
                if status and status.get("ready"):
                    peak = [max(x, y) for x, y in zip(peak, status["peaks"])]
                    if not played and status["returns"] > 70:
                        sample = json.loads(subprocess.check_output(editor + ["score"]))
                        rpc(host, "transport", revision=sample["revision"], action="play", at=0)
                        played = True
                time.sleep(.015)
            assert pump.poll() is not None, "timeout"
            result, err = pump.communicate(timeout=4)
            assert pump.returncode == 0, err.decode()
        finally:
            if pump.poll() is None:
                pump.terminate()
                pump.wait(timeout=5)
    stats = json.loads(result)
    print("Capture", stats, "peaks", peak, flush=True)
    assert played and min(peak) > .001
    assert stats["frames"] == 192000 and stats["missing_blocks"] == 0
    assert stats["sent_blocks"] == 750
    assert stats["played_return"] >= 740
    assert 3.7 < stats["elapsed"] < 4.4
    with wave.open(str(output), "rb") as wav:
        assert wav.getparams()[:4] == (2, 2, 48000, 192000)
        take = array("h", wav.readframes(192000))
    # Return was playing but only editor audio may be captured.
    assert not any(take[:30000])
    with wave.open(str(source), "rb") as wav:
        assert wav.getparams()[:3] == (2, 3, 48000)
        data = wav.readframes(2 * 48000)
    reference = [round(int.from_bytes(data[i:i+3], "little", signed=True) * 32767 / 8388607)
                 for i in range(0, len(data), 3)]
    def error(start):
        return sum(abs(take[start + n] - reference[n]) for n in range(4400, 15200, 223))
    # Start can only occur at a 256-frame callback boundary.
    shift = min(range(0, 120000, 512), key=error)
    maximum = max(abs(take[n+shift] - reference[n]) for n in range(512, len(reference)))
    print("Alignment offset", shift // 2, "frames, worst discrepancy", maximum, "PCM16 LSB", flush=True)
    assert maximum <= 1
    assert not list((work / "studio" / "live").glob("*.offer"))
    saved = rpc(host, "duplexStop")
    assert saved["saved"] and saved["blocks"] > 650, saved
    with wave.open(str(work / "studio" / "inbox" / (saved["name"] + ".wav")), "rb") as wav:
        assert wav.getparams()[:3] == (2, 2, 48000)
        actual = wav.readframes(wav.getnframes())
    with wave.open(str(source), "rb") as wav:
        audio = wav.readframes(192000)
        expected = bytearray(len(audio) // 3 * 2)
        expected[0::2], expected[1::2] = audio[1::3], audio[2::3]
    assert saved["gap_blocks"] == 0, saved
    where = expected.find(actual)
    assert where >= 0 and where % 1024 == 0, (where, len(actual))
    print("Human capture:", saved["blocks"], "exact return blocks from index", where // 1024, flush=True)
    rpc(host, "transport", revision=sample["revision"], action="stop")


def main():
    if sys.platform != "darwin":
        raise RuntimeError("The muted AudioQueue test requires macOS")
    with tempfile.TemporaryDirectory(prefix="lada-live-qa-") as directory:
        work = Path(directory)
        editor = [str(Path(sys.argv[1]).resolve()), "--workspace", str(work / "studio")]
        with subprocess.Popen(editor + ["ui-stdio"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              env=dict(os.environ, LADA_TEST_QUEUE="1")) as host:
            try:
                assert rpc(host, "ready")
                capture(host, editor, work)
                speed(host, editor)
                rpc(host, "shutdown")
            finally:
                host.stdin.close()
                host.wait(timeout=10)
        assert host.returncode == 0


if __name__ == "__main__":
    main()
