"""Bounded copied-frame renderer proof; checks real image responses and picking."""
from pathlib import Path
import argparse, hashlib, json, os, signal, struct, subprocess, time, zlib

def png(path, width, height, bgra):
    def chunk(kind, data):
        return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
    rgba=bytearray(len(bgra))
    rgba[0::4]=bgra[2::4]; rgba[1::4]=bgra[1::4]; rgba[2::4]=bgra[0::4]; rgba[3::4]=bgra[3::4]
    raw=b''.join(b'\0'+rgba[y*width*4:(y+1)*width*4] for y in range(height))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',width,height,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw))+chunk(b'IEND',b''))

def run(args):
    output=Path(args.output).resolve(); output.mkdir(parents=True,exist_ok=False)
    frame=output/'latest.frame'; log=output/'helper.log'; result={'checks':{},'commands':[],'frame_header':'<8sQIIQ','pixel_format':'BGRA8'}
    def events(kind):
        parsed=[]
        for line in log.read_text(errors='replace').splitlines():
            if line.startswith(kind+' '): parsed.append(json.loads(line[len(kind)+1:]))
        return parsed
    def wait(predicate,seconds=15):
        until=time.monotonic()+seconds
        while time.monotonic()<until:
            if predicate(): return
            if process.poll() is not None: raise RuntimeError(f'helper exited {process.returncode}: {log.read_text(errors="replace")[-3000:]}')
            time.sleep(.05)
        raise TimeoutError('Expected observation not received')
    def read():
        blob=frame.read_bytes(); magic,seq,w,h,stamp=struct.unpack('<8sQIIQ',blob[:32]); assert magic==b'ROSMFRM1'; assert len(blob)==32+w*h*4
        return seq,w,h,stamp,blob[32:]
    def send(command):
        process.stdin.write((command+'\n').encode()); process.stdin.flush(); result['commands'].append(command)
    def sample(name):
        seq,w,h,stamp,data=read(); png(output/f'{name}.png',w,h,data)
        return {'sequence':seq,'width':w,'height':h,'sha256':hashlib.sha256(data).hexdigest()},data
    started=time.monotonic(); process=None
    try:
        with log.open('wb') as logs:
            process=subprocess.Popen([str(Path(args.helper).resolve()),str(frame),'60'],stdin=subprocess.PIPE,stdout=logs,stderr=subprocess.STDOUT,start_new_session=True)
            result['helper_pid']=process.pid
            wait(lambda:frame.exists() and events('ROSM_FRAME'))
            first,data=sample('initial'); result['initial']=first
            red=sum(1 for i in range(0,len(data),4) if data[i+2]>180 and data[i]<80 and data[i+1]<80)
            blue=sum(1 for i in range(0,len(data),4) if data[i]>180 and data[i+2]<80 and data[i+1]<80)
            result['checks']['red_and_blue_pixels']=red>100 and blue>100
            result['color_pixel_counts']={'red':red,'blue':blue}
            metadata=events('ROSM_META')[-1]
            result['checks']['real_metal']=metadata['graphics_api']=='metal' and not metadata['robot_sensor']
            for color in ['red','blue']:
                event=events('ROSM_FRAME')[-1]; x,y=event[color+'_pixel']; before=len(events('ROSM_PICK'))
                send(f'pick {x/event["width"]} {y/event["height"]}'); wait(lambda:len(events('ROSM_PICK'))>before)
                hit=events('ROSM_PICK')[-1]; result[color+'_pick']=hit
                result['checks'][color+'_pick']=hit['hit'] and hit['entity']==color+'_reference'
            previous=first
            for name,command in [('orbit','orbit 60 30'),('pan','pan 50 -20'),('zoom','zoom 0.4'),('reset','reset')]:
                before=len(events('ROSM_COMMAND')); send(command); wait(lambda:len(events('ROSM_COMMAND'))>before)
                seq=read()[0]; wait(lambda:read()[0]>seq)
                current,_=sample(name); result[name]=current; result['checks'][name+'_changes_frame']=current['sha256']!=previous['sha256']; previous=current
            send('resize 640 400'); wait(lambda:read()[1:3]==(640,400)); resized,_=sample('resized'); result['resized']=resized; result['checks']['resize']=True
            send('quit'); result['helper_exit']=process.wait(timeout=10); result['checks']['clean_exit']=process.returncode==0
    finally:
        if process and process.poll() is None:
            os.killpg(process.pid,signal.SIGTERM)
            try: process.wait(timeout=5)
            except subprocess.TimeoutExpired: os.killpg(process.pid,signal.SIGKILL); process.wait(timeout=5)
        result['elapsed_seconds']=time.monotonic()-started; result['passed']=bool(result['checks']) and all(result['checks'].values())
        (output/'analysis.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2)); return 0 if result['passed'] else 1

if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--helper',required=True); p.add_argument('--output',required=True); raise SystemExit(run(p.parse_args()))
