"""Initially unmarked process: a real exec changes marker visibility, not PID/birth."""
import ctypes
import json
import os
import sys
import time
from pathlib import Path
control = Path(sys.argv[1])
stop = control.with_suffix('.stop')

def identity():

    class Unique(ctypes.Structure):
        _fields_ = [('uuid', ctypes.c_char * 16), ('birth', ctypes.c_uint64), ('parent', ctypes.c_uint64), ('version', ctypes.c_int32), ('original', ctypes.c_int32), ('reserved', ctypes.c_uint64 * 2)]
    info = Unique()
    count = ctypes.CDLL('/usr/lib/libproc.dylib').proc_pidinfo(os.getpid(), 17, 0, ctypes.byref(info), ctypes.sizeof(info))
    assert count == ctypes.sizeof(info)
    return {'pid': os.getpid(), 'birth': info.birth, 'version': info.version}
if len(sys.argv) == 2:
    control.with_suffix('.before.json').write_text(json.dumps(identity()))
    while not control.exists():
        if stop.exists():
            sys.exit(0)
        time.sleep(0.01)
    environment = dict(os.environ, ROSM_OWNERSHIP_TOKEN=control.read_text())
    os.execve(sys.executable, [sys.executable, __file__, str(control), 'marked'], environment)
else:
    control.with_suffix('.after.json').write_text(json.dumps(identity()))
    while control.exists() and not stop.exists():
        time.sleep(0.01)
