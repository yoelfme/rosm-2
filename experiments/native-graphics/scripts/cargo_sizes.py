"""Estimate archive downloads from the lock before fetching crates."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

root = Path(__file__).resolve().parents[1]
packages = tomllib.loads((root / 'gpui-probe/Cargo.lock').read_text())['package']

def size(package):
    name, version = package['name'], package['version']
    url = f'https://static.crates.io/crates/{name}/{name}-{version}.crate'
    result = subprocess.run(['curl', '--fail', '--silent', '--show-error', '--head', '--location', '--max-time', '20', url], capture_output=True, text=True)
    sizes = re.findall(r'^content-length:\s*(\d+)', result.stdout, re.M | re.I)
    return {'name': name, 'version': version, 'checksum': package['checksum'], 'url': url, 'archive_bytes': int(sizes[-1]) if sizes and result.returncode == 0 else None, 'head_exit': result.returncode}

with ThreadPoolExecutor(max_workers=16) as pool:
    records = list(pool.map(size, [p for p in packages if p.get('source', '').startswith('registry+')]))
total = sum(r['archive_bytes'] or 0 for r in records)
report = {'all_platform_archive_bytes': total, 'all_platform_archive_mib': round(total / 1024**2, 2), 'missing_sizes': sum(r['archive_bytes'] is None for r in records), 'free_bytes_before': shutil.disk_usage(root).free, 'build_allowance_bytes': 6 * 1024**3, 'minimum_free_bytes': 4 * 1024**3, 'note': 'All-platform sum is an upper bound for the native-target archive set when no sizes are missing. Extraction/build allowance is a planning reserve, not a measured installed size.', 'packages': records}
(root / 'evidence/cargo-size-estimate.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps({k: v for k, v in report.items() if k != 'packages'}, indent=2))
assert report['free_bytes_before'] > report['build_allowance_bytes'] + report['minimum_free_bytes']
