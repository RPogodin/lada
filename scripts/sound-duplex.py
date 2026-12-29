#!/usr/bin/env python3
"""Local MCP WAV client for Lada. Python 3.9+, no network or other packages."""
import argparse
import base64
import contextlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import wave


def find_binary():
    base = Path(__file__).resolve().parents[1]
    for binary in (base.parent / "MacOS/edo", base / "dist/Lada.app/Contents/MacOS/edo",
                   base / "target/release/edo", base / "target/debug/edo"):
        if binary.is_file():
            return binary
    return None


class Client:
    def __init__(self, process):
        self.p = process
        self.seq = 0

    def send(self, method, params, notification=False):
        frame = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notification:
            self.seq += 1
            frame["id"] = self.seq
        self.p.stdin.write(json.dumps(frame, separators=(",", ":")).encode() + b"\n")
        self.p.stdin.flush()
        return self.seq

    def reply(self):
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("Сервер Lada закрыл соединение")
        reply = json.loads(line)
        if "error" in reply:
            raise RuntimeError(reply["error"]["message"])
        result = reply["result"]
        if result.get("isError"):
            raise RuntimeError(result["content"][0]["text"])
        return reply["id"], result.get("structuredContent", result)

    def start(self, name="Lada WAV"):
        request = self.send("initialize", {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": name, "version": "1"}
        })
        key, info = self.reply()
        if key != request or info.get("protocolVersion") != "2025-11-25":
            raise RuntimeError("Не удалось согласовать версию MCP")
        self.send("notifications/initialized", {}, notification=True)

    def tool(self, name, **args):
        key = self.send("tools/call", {"name": name, "arguments": args})
        index, result = self.reply()
        if key != index:
            raise RuntimeError("Нарушена последовательность ответов MCP")
        return result

    def transfer(self, action, **args):
        return self.tool("sound_transfer", action=action, **args)

    def exchange(self, jobs):
        # One outstanding read and one independent push on the same connection.
        pending = {}
        for action, args in jobs.items():
            key = self.send("tools/call", {
                "name": "sound_transfer", "arguments": dict(action=action, **args)
            })
            pending[key] = action
        while pending:
            key, result = self.reply()
            yield pending.pop(key), result


def exchange(client, args):
    result = {}
    if args.info:
        result["sound_inbox"] = client.tool("sound_inbox")
    with contextlib.ExitStack() as stack:
        send = receive = None
        if args.output:
            if args.output.suffix.lower() != ".wav":
                raise ValueError("Имя выходного файла должно оканчиваться на .wav")
            if args.output.exists() or args.output.is_symlink():
                raise FileExistsError("Файл уже существует. Выберите новое имя")
            out = stack.enter_context(tempfile.NamedTemporaryFile(dir=args.output.parent,
                                                                    prefix=".lada-"))
            revision = args.revision
            if revision is None:
                revision = client.tool("score", limit=0)["revision"]
            receive = client.transfer("render", revision=revision, track=args.track,
                                      **{"from": args.from_tick, "to": args.to_tick})
        if args.upload:
            if args.upload.suffix.lower() != ".wav" or not args.upload.is_file():
                raise ValueError("Выберите локальный WAV")
            source = stack.enter_context(args.upload.open("rb"))
            total = os.fstat(source.fileno()).st_size
            send = client.transfer("begin", file=args.name or args.upload.stem,
                                   request_id=args.request_id, total_bytes=total)
        up = down = 0
        while True:
            jobs = {}
            if receive and down < receive["total_bytes"]:
                jobs["read"] = {"id": receive["id"], "offset": down}
            if send and up < total:
                piece = source.read(min(send["max_chunk_bytes"], total - up))
                if not piece:
                    raise ValueError("Исходный WAV изменился в процессе чтения")
                jobs["push"] = {"id": send["id"], "offset": up,
                                "chunk_base64": base64.b64encode(piece).decode("ascii")}
            if not jobs:
                break
            for action, receipt in client.exchange(jobs):
                if action == "read":
                    block = base64.b64decode(receipt["chunk_base64"], validate=True)
                    if (not block or down != receipt["offset"] or
                            down + len(block) != receipt["next_offset"] or
                            receipt["next_offset"] > receive["total_bytes"]):
                        raise RuntimeError("Повреждён исходящий блок WAV")
                    out.write(block)
                    down += len(block)
                else:
                    if receipt["next_offset"] != up + len(piece):
                        raise RuntimeError("Сервер не подтвердил входящий блок WAV")
                    up = receipt["next_offset"]
        if receive:
            client.transfer("close", id=receive["id"])
            out.flush()
            os.fsync(out.fileno())
            out.seek(0)
            header = out.read(44)
            if (header[:4] != b"RIFF" or header[8:12] != b"WAVE" or
                    int.from_bytes(header[40:44], "little") + 44 != down):
                raise ValueError("Не удалось проверить рендер WAV")
        if send:
            result["received"] = client.transfer("finish", id=send["id"])
        if receive:
            # Atomically publish without ever overwriting another render.
            os.link(out.name, args.output)
            result["render"] = {"path": str(args.output), "bytes": down,
                                "revision": receive["revision"],
                                "seconds": receive["seconds_with_tail"]}
    return result


def return_blocks(source, count):
    """48 kHz mono/stereo PCM16 or PCM24 -> interleaved stereo PCM16."""
    data = source.readframes(count * 256)
    if source.getsampwidth() == 3:
        converted = bytearray(len(data) // 3 * 2)
        converted[0::2] = data[1::3]
        converted[1::2] = data[2::3]
        data = converted
    if source.getnchannels() == 1:
        stereo = bytearray(len(data) * 2)
        stereo[0::4] = stereo[2::4] = data[::2]
        stereo[1::4] = stereo[3::4] = data[1::2]
        data = stereo
    return data + bytes(-len(data) % 1024)


def live(client, args):
    if args.output.suffix.lower() != ".wav":
        raise ValueError("Имя выходного файла должно оканчиваться на .wav")
    if args.output.exists() or args.output.is_symlink():
        raise FileExistsError("Файл уже существует. Выберите новое имя")
    with contextlib.ExitStack() as stack:
        source = None
        if args.return_wav:
            if not args.return_wav.is_file():
                raise ValueError("Для возврата укажите существующий WAV")
            source = stack.enter_context(wave.open(str(args.return_wav), "rb"))
            if (source.getframerate() != 48000 or source.getnchannels() not in (1, 2)
                    or source.getsampwidth() not in (2, 3) or source.getcomptype() != "NONE"):
                raise ValueError("Для возврата нужен WAV 48 кГц, PCM16 или PCM24, моно или стерео")
        temp = stack.enter_context(tempfile.NamedTemporaryFile(dir=args.output.parent, prefix=".lada-"))
        invitation = client.tool("sound_live", action="offer")
        key = invitation["id"]
        print("Lada Live · " + key[:6].upper() +
              " · В Lada откройте Sound → Живой обмен по MCP и выберите этот код.",
              file=sys.stderr, flush=True)
        state = invitation
        while state["state"] == "pending":
            time.sleep(.15)
            state = client.tool("sound_live", action="status", id=key)
        if state["state"] != "open":
            raise RuntimeError("Время приглашения истекло")
        print("Соединение установлено. Можно играть.", file=sys.stderr, flush=True)
        frames = round(args.live * 48000)
        blocks = (frames + 255) // 256
        pending = b""
        index = written = sent = skipped = 0
        latencies = []
        began = last = time.monotonic()
        with wave.open(temp, "wb") as target:
            target.setparams((2, 2, 48000, 0, "NONE", "not compressed"))
            while index < blocks:
                # The return WAV is prerecorded, so it can start immediately
                # and refill ahead of playback. Leave 18 blocks (96 ms)
                # of headroom after a normal six-block capture wait. A busy
                # decoder or a scheduling pause must not starve the return.
                planned = min(blocks - sent, max(0, 24 - (sent - state["played_return"])))
                if source and not pending and planned:
                    pending = return_blocks(source, planned)
                    if not pending:
                        source = None
                packet = {"id": key, "read_blocks": min(6, blocks - index), "wait_ms": 60}
                if pending:
                    packet["send_pcm16"] = base64.b64encode(pending).decode("ascii")
                now = time.monotonic()
                state = client.tool("sound_live", action="exchange", **packet)
                latencies.append(1000 * (time.monotonic() - now))
                if state["state"] != "open":
                    raise RuntimeError("Обмен завершился раньше времени")
                accepted = state["accepted_blocks"]
                sent += accepted
                pending = pending[accepted * 1024:]
                pcm = base64.b64decode(state.get("pcm16", ""), validate=True)
                if len(pcm) != len(state["indices"]) * 1024:
                    raise RuntimeError("Неполный блок")
                for i, sequence in enumerate(state["indices"]):
                    if sequence < index or sequence > 900 * 48000 // 256:
                        raise RuntimeError("Нарушена последовательность звуковых блоков")
                    while index < min(sequence, blocks):
                        n = min(256, frames - written)
                        target.writeframesraw(bytes(n * 4))
                        written += n
                        index += 1
                        skipped += 1
                    if written < frames:
                        n = min(256, frames - written)
                        target.writeframesraw(pcm[i * 1024:i * 1024 + n * 4])
                        written += n
                        index += 1
                    last = time.monotonic()
                if time.monotonic() - last > 3:
                    raise RuntimeError("Lada не передаёт звук. Проверьте устройство вывода")
        elapsed = time.monotonic() - began
        client.tool("sound_live", action="close", id=key)
        temp.flush()
        os.fsync(temp.fileno())
        os.link(temp.name, args.output)
        latencies.sort()
        return {"capture": str(args.output), "seconds": written / 48000,
                "frames": written, "elapsed": elapsed, "missing_blocks": skipped,
                "sent_blocks": sent, "played_return": state["played_return"],
                "return_stops": state["return_stops"],
                "exchange_wait_included_ms_p95": latencies[int(len(latencies) * .95)]}


def main():
    parser = argparse.ArgumentParser(description="Двусторонний обмен WAV с Lada по MCP без сети")
    parser.add_argument("--binary", type=Path, default=find_binary(), help="Путь к исполняемому edo")
    parser.add_argument("--workspace", type=Path, help="Другая рабочая папка Lada")
    parser.add_argument("--info", action="store_true", help="Получить текущий запрос Sound и список WAV")
    parser.add_argument("--live", type=float, metavar="SECONDS",
                        help="Записать звук работающего редактора через sound_live после подключения")
    parser.add_argument("--return-wav", type=Path, help="Одновременно проиграть ответ в Lada через --live")
    parser.add_argument("--upload", type=Path, help="Передать локальный WAV во входящие")
    parser.add_argument("--name", help="Новое имя WAV без расширения")
    parser.add_argument("--request-id", help="Проверить актуальность запроса Sound по id")
    parser.add_argument("--output", type=Path, help="Сохранить рендер Lada как новый WAV")
    parser.add_argument("--from-tick", type=int, help="Первый тик рендера")
    parser.add_argument("--to-tick", type=int, help="Граница рендера, исключая этот тик")
    parser.add_argument("--track", type=int, help="Рендер только одной дорожки по ID")
    parser.add_argument("--revision", type=int, help="Рендер только при совпадении версии")
    args = parser.parse_args()
    if not args.binary:
        parser.error("Укажите --binary с путём к edo")
    if not (args.output or args.upload or args.info):
        parser.error("Укажите --info, --upload или --output")
    if (args.name or args.request_id) and not args.upload:
        parser.error("Для --name и --request-id укажите --upload")
    if not args.output and any(x is not None for x in
                               (args.track, args.from_tick, args.to_tick, args.revision)):
        parser.error("Для параметров рендера нужен --output")
    if args.live is not None:
        if not .1 <= args.live <= 840 or not args.output:
            parser.error("Укажите --live от 0,1 до 840 секунд и новый файл --output")
        if args.info or args.upload or any(x is not None for x in
                                          (args.track, args.from_tick, args.to_tick, args.revision)):
            parser.error("Параметры файлового обмена не применяются к --live")
    elif args.return_wav:
        parser.error("--return-wav используется только вместе с --live")
    command = [args.binary.resolve(), "mcp", "--review-only"]
    if args.workspace:
        command += ["--workspace", args.workspace]
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        client = Client(process)
        try:
            client.start("Lada Live" if args.live is not None else "Lada WAV")
            result = live(client, args) if args.live is not None else exchange(client, args)
        except BaseException:
            process.terminate()
            raise
        process.stdin.close()
        if process.wait(timeout=10) != 0:
            raise RuntimeError("Сервер завершился с ошибкой")
    print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RuntimeError, OSError, EOFError, wave.Error, subprocess.SubprocessError) as error:
        sys.exit(str(error))
