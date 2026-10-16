#!/usr/bin/env python3
"""Verify repository pins without installing or changing a global toolchain."""
import hashlib,json,subprocess,tomllib
from pathlib import Path
root=Path(__file__).resolve().parents[1]
pin=tomllib.loads((root/'rust-toolchain.toml').read_text())['toolchain']['channel']
version=subprocess.check_output(['rustc','--version'],text=True).split()[1]
assert version==pin,f'Expected Rust {pin}; found {version}. Select the pinned compiler locally.'
provenance=json.loads((root/'runtime-inputs/provenance.json').read_text())
assert {p['closure'] for p in provenance['inputs']}=={'ros','harmonic'}
for closure in provenance['inputs']:
    for file in closure['files']:
        path=root/'runtime-inputs'/file['path']
        assert hashlib.sha256(path.read_bytes()).hexdigest()==file['sha256'],str(path)
print(f'Rust {pin}; separate native input digests match preserved provenance')
