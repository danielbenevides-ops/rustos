"""Cross-platform QEMU serial process supervision."""

from __future__ import annotations

import codecs
import os
import re
import signal
import subprocess
import sys
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Mapping, Optional, Sequence

from .markers import MarkerMatch, normalize


@dataclass(frozen=True)
class Observation:
    kind: str  # marker, timeout, or exit
    name: Optional[str] = None
    match: Optional[MarkerMatch] = None
    returncode: Optional[int] = None


class SerialMonitor:
    """Run QEMU with piped serial I/O and retain a normalized match transcript."""

    def __init__(
        self,
        argv: Sequence[str],
        log_path: Path,
        *,
        env: Optional[Mapping[str, str]] = None,
        echo: bool = True,
    ) -> None:
        self.argv = tuple(argv)
        self.log_path = Path(log_path)
        self.env = dict(env) if env else None
        self.echo = echo
        self.process: Optional[subprocess.Popen[bytes]] = None
        self._log = None
        self._reader: Optional[threading.Thread] = None
        self._condition = threading.Condition()
        self._text = ""
        self._pending = ""
        self._eof = False
        self._reader_error: Optional[str] = None

    @property
    def text(self) -> str:
        with self._condition:
            return self._text

    @property
    def returncode(self) -> Optional[int]:
        return self.process.poll() if self.process else None

    def start(self) -> None:
        self.log_path.parent.mkdir(parents=True, exist_ok=True)
        self._log = self.log_path.open("wb")
        try:
            self.process = subprocess.Popen(
                self.argv,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                bufsize=0,
                env=self.env,
                start_new_session=os.name == "posix",
                creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == "nt" else 0,
            )
        except Exception:
            self._log.close()
            raise
        self._reader = threading.Thread(
            target=self._read_serial,
            name=f"serial-reader-{self.process.pid}",
            daemon=True,
        )
        self._reader.start()

    def _emit(self, chunk: bytes) -> None:
        if not self.echo:
            return
        try:
            stream = getattr(sys.stdout, "buffer", None)
            if stream is not None:
                stream.write(chunk)
                stream.flush()
            else:
                sys.stdout.write(chunk.decode("utf-8", "replace"))
                sys.stdout.flush()
        except (BrokenPipeError, OSError, ValueError):
            self.echo = False

    @staticmethod
    def _complete_prefix(data: str) -> int:
        """Keep split CRLF and split terminal escapes for the next chunk."""
        end = len(data)
        if data.endswith("\r"):
            end -= 1
        escape = data.rfind("\x1b", 0, end)
        if escape >= 0:
            tail = data[escape:end]
            if tail.startswith("\x1b["):
                complete = re.match(r"\x1b\[[0-?]*[ -/]*[@-~]", tail) is not None
            elif tail.startswith("\x1b]"):
                complete = "\x07" in tail[2:] or "\x1b\\" in tail[2:]
            else:
                complete = len(tail) >= 2
            if not complete:
                end = min(end, escape)
        return end

    def _append(self, decoded: str, *, final: bool = False) -> None:
        with self._condition:
            self._pending += decoded
            end = len(self._pending) if final else self._complete_prefix(self._pending)
            complete, self._pending = self._pending[:end], self._pending[end:]
            self._text += normalize(complete)
            if final:
                self._eof = True
            self._condition.notify_all()

    def _read_serial(self) -> None:
        assert self.process is not None and self.process.stdout is not None
        decoder = codecs.getincrementaldecoder("utf-8")("replace")
        try:
            while True:
                chunk = self.process.stdout.read(4096)
                if not chunk:
                    break
                if self._log:
                    self._log.write(chunk)
                    self._log.flush()
                self._emit(chunk)
                self._append(decoder.decode(chunk))
            tail = decoder.decode(b"", final=True)
            if tail or self._pending:
                self._append(tail, final=True)
            else:
                self._append("", final=True)
        except Exception as exc:  # reader errors must wake the main thread
            with self._condition:
                self._reader_error = f"{type(exc).__name__}: {exc}"
                self._eof = True
                self._condition.notify_all()
        finally:
            if self._log:
                self._log.flush()

    def wait_for(
        self,
        patterns: Mapping[str, re.Pattern[str]],
        *,
        since: int = 0,
        timeout: float,
    ) -> Observation:
        deadline = time.monotonic() + max(0.0, timeout)
        with self._condition:
            while True:
                for name, regex in patterns.items():
                    found = regex.search(self._text, since)
                    if found:
                        match = MarkerMatch(
                            name,
                            found.start(),
                            found.end(),
                            found.group(0).strip()[:200],
                        )
                        return Observation("marker", name, match)
                if self._eof:
                    return Observation(
                        "exit", returncode=self.process.poll() if self.process else None
                    )
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    return Observation("timeout")
                self._condition.wait(min(remaining, 0.25))

    def send_line(self, line: str) -> None:
        if "\n" in line or "\r" in line:
            raise ValueError("send_line accepts exactly one logical line")
        if not self.process or not self.process.stdin or self.process.poll() is not None:
            raise BrokenPipeError("QEMU serial input is not available")
        self.process.stdin.write(line.encode("utf-8") + b"\r")
        self.process.stdin.flush()

    def stop(self, grace: float = 3.0) -> None:
        """Terminate QEMU and reap it; called for both success and failure."""
        process = self.process
        if process and process.poll() is None:
            try:
                if os.name == "posix":
                    os.killpg(process.pid, signal.SIGTERM)
                else:
                    process.terminate()
                process.wait(timeout=grace)
            except (ProcessLookupError, subprocess.TimeoutExpired):
                if process.poll() is None:
                    if os.name == "posix":
                        os.killpg(process.pid, signal.SIGKILL)
                    else:
                        process.kill()
                    process.wait(timeout=grace)
        if self._reader:
            self._reader.join(timeout=grace)
        if process and process.stdin:
            try:
                process.stdin.close()
            except OSError:
                pass
        if process and process.stdout:
            try:
                process.stdout.close()
            except OSError:
                pass
        if self._log:
            self._log.close()

    @property
    def reader_error(self) -> Optional[str]:
        return self._reader_error
