"""The model contract: one Image message in, one (v, w) command out.

Kept free of rclpy so the training script and the test use it as is.
"""
import cv2
import numpy as np

INPUT_HEIGHT = 66
INPUT_WIDTH = 200


def image_to_tensor(msg):
    """Return the model input for an rgb8 or bgr8 Image: 1x3x66x200 float32, RGB in 0-1."""
    if msg.encoding not in ('rgb8', 'bgr8'):
        raise ValueError(f'unsupported image encoding {msg.encoding!r}; expected rgb8 or bgr8')
    rows = np.frombuffer(msg.data, dtype=np.uint8).reshape(msg.height, msg.step)
    frame = rows[:, :msg.width * 3].reshape(msg.height, msg.width, 3)
    if msg.encoding == 'bgr8':
        frame = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
    crop = frame[msg.height // 2:]  # the bottom half: rows 240-480 of a 640x480 frame
    small = cv2.resize(crop, (INPUT_WIDTH, INPUT_HEIGHT), interpolation=cv2.INTER_AREA)
    return (small.astype(np.float32) / 255.0).transpose(2, 0, 1)[np.newaxis].copy()


def predict(session, msg, max_v=0.0):
    """Run the model on an Image and return (v, w).

    A positive max_v scales v down to max_v and w by the same factor, so the
    path curvature w / v is kept.
    """
    tensor = image_to_tensor(msg)
    v, w = session.run(None, {session.get_inputs()[0].name: tensor})[0].reshape(-1)[:2]
    v, w = float(v), float(w)
    if max_v > 0.0 and abs(v) > max_v:
        scale = max_v / abs(v)
        v, w = v * scale, w * scale
    return v, w
