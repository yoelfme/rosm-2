"""Content-identified overlay checks, isolated from the ROS executor.

A cached digest is reused only for the same kernel file identity, size, mtime and
ctime (including the link's own identity). Traversal still detects additions and
removals on every verification. No failed or partial scan becomes a valid cache.
"""
import hashlib
import queue
import threading
from concurrent.futures import Future
from pathlib import Path


class ContextChanged(RuntimeError):
    pass


class OverlayIntegrity:
    def __init__(self, overlays):
        self.overlays = overlays
        self.cache = {}
        self.closed = threading.Event()
        self.jobs = queue.Queue(maxsize=1)
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    @staticmethod
    def _signature(path):
        def values(stat):
            return (stat.st_dev, stat.st_ino, stat.st_size,
                    stat.st_mtime_ns, stat.st_ctime_ns, stat.st_mode)
        return values(path.lstat()), values(path.stat())

    def verify(self):
        fresh = {}
        try:
            for overlay in self.overlays:
                base = Path(overlay['prefix'])
                if not base.is_dir():
                    raise ContextChanged('context_changed: overlay prefix unavailable')
                actual = {}
                for path in base.rglob('*'):
                    if self.closed.is_set():
                        raise ContextChanged('context_changed: overlay verification cancelled')
                    if '__pycache__' in path.parts or path.suffix == '.pyc':
                        continue
                    if path.is_dir():
                        if path.is_symlink():
                            raise ContextChanged('context_changed: overlay directory symlink')
                        continue
                    if not path.is_file():
                        raise ContextChanged('context_changed: overlay artifact unavailable')
                    signature = self._signature(path)
                    cached = self.cache.get(str(path))
                    if cached is not None and cached[0] == signature:
                        digest = cached[1]
                    else:
                        digestor = hashlib.sha256()
                        with path.open('rb') as source:
                            for block in iter(lambda: source.read(64 * 1024), b''):
                                if self.closed.is_set():
                                    raise ContextChanged('context_changed: overlay verification cancelled')
                                digestor.update(block)
                        digest = digestor.hexdigest()
                    if signature != self._signature(path):
                        raise ContextChanged('context_changed: overlay artifact changed during verification')
                    actual[str(path.relative_to(base))] = digest
                    fresh[str(path)] = (signature, digest)
                if actual != overlay['files']:
                    raise ContextChanged('context_changed: overlay artifacts changed; replace this worker with a newly resolved context')
        except OSError as error:
            raise ContextChanged('context_changed: overlay artifacts unavailable: '+str(error)) from error
        self.cache = fresh

    def request(self):
        future = Future()
        self.jobs.put_nowait(future)
        return future

    def _run(self):
        while not self.closed.is_set():
            future = self.jobs.get()
            if future is None:
                return
            try:
                self.verify()
            except Exception as error:
                future.set_exception(error)
            else:
                future.set_result(None)

    def close(self):
        self.closed.set()
        try:
            self.jobs.put_nowait(None)
        except queue.Full:
            pass
