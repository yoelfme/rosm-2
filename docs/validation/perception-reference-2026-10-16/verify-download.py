#!/usr/bin/env python3
import datetime, gzip, hashlib, json, subprocess, sys, tarfile
from pathlib import Path

metadata_path, index_path, result_path = map(Path, sys.argv[1:4])
metadata = json.loads(metadata_path.read_text())
index = json.loads(index_path.read_text())
repository = 'yoelfme/rosm-2'
release = json.loads(subprocess.check_output(['gh','api',f'repos/{repository}/releases/{metadata["release_id"]}']))
assert release['draft'] is True, 'Evidence store unexpectedly published'
assets = [a for a in release['assets'] if a['name'] == metadata['asset_name']]
assert len(assets) == 1, 'Expected one uniquely named uploaded asset'
asset = assets[0]
assert asset['state'] == 'uploaded' and asset['size'] == metadata['bytes'], 'Remote asset incomplete or size differs'
expected_digest = 'sha256:' + metadata['sha256']
assert not asset.get('digest') or asset['digest'] == expected_digest, 'Remote digest differs'
assert index['archive_sha256'] == metadata['sha256'], 'Index identifies a different archive'
result_path.parent.mkdir(parents=True, exist_ok=True)
download = result_path.with_suffix('.download.tar')
with download.open('xb') as output:
    subprocess.run(['gh','api','-H','Accept: application/octet-stream',f'repos/{repository}/releases/assets/{asset["id"]}'],stdout=output,check=True)
print('Authenticated download completed; verifying archive and members.',flush=True)
def digest_file(stream):
    h=hashlib.sha256(); n=0
    while chunk := stream.read(1024*1024):
        n += len(chunk); h.update(chunk)
    return n,h.hexdigest()
with download.open('rb') as stream:
    size,sha=digest_file(stream)
assert size == metadata['bytes'] and sha == metadata['sha256'], 'Downloaded archive differs'
expected={e['path']:e for e in index['members']}
assert len(expected)==len(index['members']), 'Duplicate index member'
seen=set(); decoded=0
with tarfile.open(download,'r:') as archive:
    for member in archive:
        assert member.isfile(), f'Unexpected archive member type: {member.name}'
        assert member.name not in seen and member.name in expected, f'Unexpected or duplicate member: {member.name}'
        entry=expected[member.name]; seen.add(member.name)
        with archive.extractfile(member) as stream:
            count,digest=digest_file(stream)
        assert count==entry['bytes'] and digest==entry['sha256'], f'Original member differs: {member.name}'
        if 'decoded_sha256' in entry:
            with archive.extractfile(member) as stream, gzip.GzipFile(fileobj=stream) as plain:
                count,digest=digest_file(plain)
            assert count==entry['decoded_bytes'] and digest==entry['decoded_sha256'], f'Decoded member differs: {member.name}'
            decoded+=1
assert seen==expected.keys(), 'Missing archive members'
result={
    'schema_version':1,'verified_at':datetime.datetime.now(datetime.timezone.utc).isoformat(),
    'repository':repository,'release_id':release['id'],'release_tag':release['tag_name'],
    'release_url':release['html_url'],'release_is_draft':release['draft'],
    'asset_id':asset['id'],'asset_name':asset['name'],'asset_api_url':asset['url'],
    'browser_download_url':asset['browser_download_url'],'provider_digest':asset.get('digest'),
    'bytes':size,'sha256':sha,'member_count':len(seen),'decoded_gzip_members':decoded,
    'member_index_sha256':hashlib.sha256(index_path.read_bytes()).hexdigest(),
    'verification':'Authenticated independent download; archive, every original member and every declared decoded gzip hash/size verified. No archive extraction paths executed.',
    'access':'Private unpublished draft; authenticated repository write access required for draft access.'
}
result_path.write_text(json.dumps(result,indent=2)+'\n')
download.unlink()
print(json.dumps(result),flush=True)
