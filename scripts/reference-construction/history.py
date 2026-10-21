"""Verify immutable original archives and derive the complete original attempt ledger."""
import gzip
import hashlib
import json
from pathlib import Path
import tarfile
PINS={'wheeled':'d9e109c397b84958b7f27f0329531e83c066f678bd8f99241319413200d4f88c','mechanism':'259f23d4ce8d2124222d1092b440631d3ce69712ba57eeef69799d708e089917','perception':'b8fd63925753473bf113adaeb8320b846adb67f5ace2a5bffc6ed678e6ccedf4','resource':'5e47509f94185bf201bb0a1f8b09be835f15e73533b94899c0b77c5bfc61aae6'}
def need(ok,message):
 if not ok:raise ValueError(message)
def stream_digest(stream):
 h=hashlib.sha256();size=0
 for chunk in iter(lambda:stream.read(1024*1024),b''):h.update(chunk);size+=len(chunk)
 return size,h.hexdigest()
def file_digest(path):
 with path.open('rb') as f:return stream_digest(f)[1]
def verify(package,archive_paths):
 results={}
 for family,expected in PINS.items():
  root=package/'historical'/family;meta=json.loads((root/'archive.json').read_text());index=json.loads((root/'archive-index.json').read_text())
  need(meta['sha256']==index['archive_sha256']==expected,'historical archive identity substituted: '+family)
  archive=Path(archive_paths[family]);need(file_digest(archive)==expected,'historical original archive bytes differ: '+family)
  entries={e['path']:e for e in index['members']};need(len(entries)==len(index['members']),'duplicate original archive member')
  ledger={};decoded=0
  with tarfile.open(archive,'r:*') as tar:
   members=tar.getmembers();need(all(m.isfile() or m.isdir() for m in members),'unsafe historical archive member')
   files=[m for m in members if m.isfile()];need(len(files)==len(entries) and {m.name for m in files}==set(entries),'original archive/member ledger differs')
   for member in files:
    entry=entries[member.name]
    with tar.extractfile(member) as stream:size,digest=stream_digest(stream)
    need(size==entry['bytes'] and digest==entry['sha256'],'original member differs: '+member.name)
    if 'decoded_sha256' in entry:
     with tar.extractfile(member) as raw,gzip.GzipFile(fileobj=raw) as stream:size,digest=stream_digest(stream)
     need(size==entry['decoded_bytes'] and digest==entry['decoded_sha256'],'decoded original differs: '+member.name);decoded+=1
    if Path(member.name).name in ('attempt.json','source-state.json','request.json','capture-result.json'):
     name=str(Path(member.name).parent)
     with tar.extractfile(member) as stream:value=json.load(stream)
     ledger.setdefault(name,{})[Path(member.name).name]=value
  # Some earliest failed launches have incomplete metadata. Keep them, do not invent it.
  attempts={name:record for name,record in ledger.items() if 'attempt.json' in record}
  need(bool(attempts),'original failure ledger absent')
  results[family]={'archive_sha256':expected,'original_members':len(entries),'decoded_streams':decoded,'attempts':attempts,'scope':'original statuses and source states; later interpretation never rewrites failed observations'}
 return results
