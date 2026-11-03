"""Drive the f1 car with a red-line expert over gz transport and record frames for train.py (#232).

usage: record_sim.py <out dir> <expert|noisy|dagger> <noise rad/s> <seed> [model.onnx];
train/record_sim.sh starts it.

The expert is the lap-gate follower (experiments/e2e-line-follower, same gains), but it steers
on the red line's centroid in rows 242-290, nearer the horizon, and drives at 4-5 m/s. Every
command reaches the car 70 ms late, as in the window (#247). With the follower's rows 250-330
and that delay, the expert itself turns round in montmelo_line's first chicane; with rows
242-290 it laps at 60 and 80 ms. In `noisy` mode a held random
steering offset is added to what the car receives (DART), but each frame's label stays the clean
expert command, so the data shows off-centre states and the way back to the line. In `dagger`
mode the ONNX model drives and the expert takes over while the line is out of view or more than
35% off centre, so the data shows the states the model itself gets into (DAgger).

Every 2nd camera frame is saved as frames/fNNNNNN.png with its label in label.csv (image,v,w).
Frames after the line has been out of view for more than 60 frames (3 s) are not labelled (the
expert's held w is stale), and nor are the last 10 s of a run that does not end in a lap.
"""
import csv
import math
import os
import sys
import threading
import time

import cv2
import numpy as np
from gz.msgs10.image_pb2 import Image
from gz.msgs10.odometry_pb2 import Odometry
from gz.msgs10.twist_pb2 import Twist
from gz.transport13 import Node

V_MIN, V_MAX, W_MAX, A_MAX, KP, KD = 4.0, 5.0, 2.5, 8.0, 1.5, 0.5
BAND = slice(242, 290)
DELAY_S = 0.07
LIMIT_S, SAVE_EVERY, LOST_MAX, TAIL = 400.0, 2, 60, 200

out, mode, noise_sd, seed = sys.argv[1], sys.argv[2], float(sys.argv[3]), int(sys.argv[4])
if mode not in ('expert', 'noisy', 'dagger'):
    sys.exit(f'mode must be expert, noisy or dagger, not {mode!r}')
if mode == 'dagger':
    from types import SimpleNamespace
    import onnxruntime as ort
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'ws', 'src', 'e2e_pilot'))
    from e2e_pilot.pilot import predict
    session = ort.InferenceSession(sys.argv[5], providers=['CPUExecutionProvider'])
os.makedirs(f'{out}/frames', exist_ok=True)
rng = np.random.default_rng(seed)
node = Node()
pub = node.advertise('/f1/cmd_vel', Twist)
st = dict(err=0.0, w=0.0, noise=0.0, frame=0, lost=0, start=None, last=None, t0=None, path=0.0,
          left=False, check=None, done=None)
rows = []  # (image, v, w, line lost for this many frames)


def on_image(msg):
    if st['done']:
        return
    rgb = np.frombuffer(msg.data, np.uint8).reshape(msg.height, msg.step)[:, :msg.width * 3].reshape(msg.height, msg.width, 3)
    px = rgb[BAND].astype(np.int16)
    cols = np.nonzero((px[..., 0] > 150) & (px[..., 1] < 80) & (px[..., 2] < 80))[1]
    if cols.size:
        err = (cols.mean() - msg.width / 2) / (msg.width / 2)
        v = float(np.clip(V_MAX - 6.0 * abs(err), V_MIN, V_MAX))
        w_max = min(W_MAX, A_MAX / v)
        st['w'] = float(np.clip(-KP * err - KD * (err - st['err']), -w_max, w_max))
        st['err'], st['lost'] = err, 0
    else:
        err, v, st['lost'] = None, V_MIN, st['lost'] + 1  # line lost: keep turning the same way
    if mode == 'noisy' and st['frame'] % 20 == 0:
        st['noise'] = float(np.clip(rng.normal(0, noise_sd), -1.5, 1.5)) if rng.random() < 0.5 else 0.0
    cmd = Twist()
    cmd.linear.x, cmd.angular.z = v, float(np.clip(st['w'] + st['noise'], -W_MAX, W_MAX))
    if mode == 'dagger' and err is not None and abs(err) <= 0.35:
        image = SimpleNamespace(encoding='rgb8', height=msg.height, width=msg.width, step=msg.step, data=msg.data)
        cmd.linear.x, cmd.angular.z = predict(session, image)
    threading.Timer(DELAY_S, pub.publish, [cmd]).start()
    if st['frame'] % SAVE_EVERY == 0:
        name = f'frames/f{st["frame"]:06d}.png'
        cv2.imwrite(f'{out}/{name}', cv2.cvtColor(rgb, cv2.COLOR_RGB2BGR))
        rows.append((name, round(v, 4), round(st['w'], 5), st['lost']))
    st['frame'] += 1


def on_odom(msg):
    if st['done']:
        return
    t = msg.header.stamp.sec + msg.header.stamp.nsec * 1e-9
    p = (msg.pose.position.x, msg.pose.position.y)
    if st['start'] is None:
        st.update(start=p, last=p, t0=t, check=(t, 0.0))
        return
    st['path'] += math.dist(p, st['last'])
    st['last'] = p
    q = msg.pose.orientation
    roll = math.atan2(2 * (q.w * q.x + q.y * q.z), 1 - 2 * (q.x * q.x + q.y * q.y))
    st['left'] = st['left'] or math.dist(p, st['start']) > 10
    if abs(roll) > 0.6:
        st['done'] = 'ROLLED'
    elif st['left'] and math.dist(p, st['start']) < 4 and st['path'] > 50:
        st['done'] = 'LAP'
    elif t - st['t0'] > LIMIT_S:
        st['done'] = 'NO LAP'
    elif t - st['check'][0] > 8:
        if st['path'] - st['check'][1] < 2.4:
            st['done'] = 'STUCK'
        st['check'] = (t, st['path'])


node.subscribe(Image, '/f1/camera/image_raw', on_image)
node.subscribe(Odometry, '/f1/odom', on_odom)
while not st['done']:
    time.sleep(0.1)
pub.publish(Twist())
keep = rows if st['done'] == 'LAP' else rows[:max(0, len(rows) - TAIL // SAVE_EVERY)]
with open(f'{out}/label.csv', 'w', newline='') as f:
    writer = csv.writer(f)
    writer.writerow(['image', 'v', 'w'])
    writer.writerows(r[:3] for r in keep if r[3] <= LOST_MAX)
print(f'{st["done"]} after {st["path"]:.0f} m; {len(rows)} frames saved, '
      f'{sum(r[3] <= LOST_MAX for r in keep)} labelled in {out}/label.csv', flush=True)
