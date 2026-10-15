"""Change cwd after Pixi activation, which may select the workspace directory."""
import json
import os
from pathlib import Path
import sys

os.chdir(Path(__file__).resolve().parents[1] / ".local/repeat-cwd")
print(json.dumps({"activated_process_cwd": os.getcwd(), "command": sys.argv[1:]}), flush=True)
os.execvp(sys.argv[1], sys.argv[1:])
