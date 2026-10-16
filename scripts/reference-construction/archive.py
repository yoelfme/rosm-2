#!/usr/bin/env python3
"""Seal or independently verify exact bytes, including honestly incomplete gzip files."""
import sys
sys.dont_write_bytecode=True
import argparse
import gzip
import hashlib
import json
from pathlib import Path,PurePosixPath
import tarfile
import zlib

def digest(stream):
 h=hashlib.sha256();size=0
 for chunk in iter(lambda:stream.read(1024*1024),b''):size+=len(chunk);h.update(chunk)
 return size,h.hexdigest()
def file_identity(path):
 with path.open('rb') as f:return digest(f)
def decoded(stream):
 try:
  if stream.read(2)!=b'\x1f\x8b':return {'gzip_status':'incomplete','gzip_error':'missing gzip header'}
  stream.seek(0)
  with gzip.GzipFile(fileobj=stream) as f:size,sha=digest(f)
  return {'gzip_status':'complete','decoded_bytes':size,'decoded_sha256':sha}
 except (EOFError,OSError,zlib.error) as error:return {'gzip_status':'incomplete','gzip_error':type(error).__name__+': '+str(error)}
def safe(name):
 p=PurePosixPath(name)
 if p.is_absolute() or '..' in p.parts or p.as_posix()!=name or '\\' in name:raise ValueError('unsafe archive path')
def verify(archive,index):
 size,sha=file_identity(archive)
 if (size,sha)!=(index['bytes'],index['sha256']):raise ValueError('archive bytes differ')
 entries={e['path']:e for e in index['members']}
 if len(entries)!=len(index['members']):raise ValueError('duplicate index member')
 for name in entries:safe(name)
 with tarfile.open(archive,'r:') as tar:
  members=tar.getmembers()
  if len(members)!=len(entries) or {m.name for m in members}!=set(entries) or not all(m.isfile() for m in members):raise ValueError('archive member inventory differs')
  for m in members:
   e=entries[m.name]
   with tar.extractfile(m) as f:observed=digest(f)
   if observed!=(e['bytes'],e['sha256']):raise ValueError('archive member bytes differ: '+m.name)
   if m.name.endswith('.gz'):
    with tar.extractfile(m) as f:got=decoded(f)
    if got!={k:v for k,v in e.items() if k.startswith(('gzip_','decoded_'))}:raise ValueError('decoded status differs: '+m.name)
 return {'archive_sha256':sha,'verified_members':len(entries),'incomplete_gzip_members':[e['path'] for e in entries.values() if e.get('gzip_status')=='incomplete'],'construction_claim':'byte preservation only; incomplete streams remain incomplete'}
def seal(mapping,output,name):
 output.mkdir(parents=True,exist_ok=True);temporary=output/(name+'.pending.tar')
 entries=[];seen=set()
 with temporary.open('xb') as target,tarfile.open(fileobj=target,mode='w',format=tarfile.PAX_FORMAT) as tar:
  for prefix,origin in sorted(mapping.items()):
   source=Path(origin);paths=[source] if source.is_file() else sorted(source.rglob('*'))
   for path in paths:
    if path.is_symlink():raise ValueError('source symlink cannot be frozen')
    if path.is_dir():continue
    member=prefix if source.is_file() else prefix+'/'+path.relative_to(source).as_posix();safe(member)
    if member in seen:raise ValueError('duplicate archive member')
    seen.add(member);size,sha=file_identity(path);entry={'path':member,'bytes':size,'sha256':sha}
    if member.endswith('.gz'):
     with path.open('rb') as f:entry.update(decoded(f))
    info=tarfile.TarInfo(member);info.size=size;info.mode=0o644;info.mtime=0
    with path.open('rb') as f:tar.addfile(info,f)
    entries.append(entry)
 size,sha=file_identity(temporary);archive=output/(name+'-'+sha[:16]+'.tar')
 if archive.exists():raise ValueError('archive already exists')
 temporary.rename(archive);index={'schema_version':1,'filename':archive.name,'bytes':size,'sha256':sha,'members':entries};index_path=archive.with_suffix('.index.json');index_path.write_text(json.dumps(index,indent=2)+'\n')
 checked=verify(archive,index);print(json.dumps({'archive':str(archive),'index':str(index_path),**checked},indent=2))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);sub=p.add_subparsers(dest='command',required=True)
 s=sub.add_parser('seal');s.add_argument('--map',type=Path,required=True);s.add_argument('--output',type=Path,required=True);s.add_argument('--name',required=True)
 v=sub.add_parser('verify');v.add_argument('archive',type=Path);v.add_argument('index',type=Path)
 a=p.parse_args()
 if a.command=='seal':seal(json.loads(a.map.read_text()),a.output,a.name)
 else:print(json.dumps(verify(a.archive,json.loads(a.index.read_text())),indent=2))
