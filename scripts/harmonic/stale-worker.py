#!/usr/bin/env python3
"""Test-only wire fault: retain real frames, deliver one old-generation completion."""
import json
from pathlib import Path
import subprocess
import sys

raw = Path(sys.argv[1])
worker = subprocess.Popen(sys.argv[2:], stdout=subprocess.PIPE, text=True)
with raw.open('x') as log:
    for line in worker.stdout:
        log.write(line)
        log.flush()
        message = json.loads(line)
        if message['type'] == 'complete' and message['request_id'] == '2':
            message['stamp']['identity']['run']['generation'] = 0
        print(json.dumps(message), flush=True)
raise SystemExit(worker.wait())
