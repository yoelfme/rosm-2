from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort
import pytest
from onnx import TensorProto, helper
from sensor_msgs.msg import Image

from e2e_pilot.pilot import image_to_tensor, predict


@pytest.fixture(scope='module')
def session():
    """A tiny model with the pilot contract: v = 4 + mean(image), w = -1.5."""
    graph = helper.make_graph(
        [
            helper.make_node('ReduceMean', ['image'], ['mean'], axes=[1, 2, 3], keepdims=0),
            helper.make_node('Unsqueeze', ['mean', 'one'], ['mean2']),
            helper.make_node('Mul', ['mean2', 'pick_v'], ['scaled']),
            helper.make_node('Add', ['scaled', 'base'], ['cmd']),
        ],
        'fixture',
        [helper.make_tensor_value_info('image', TensorProto.FLOAT, [1, 3, 66, 200])],
        [helper.make_tensor_value_info('cmd', TensorProto.FLOAT, [1, 2])],
        [
            helper.make_tensor('one', TensorProto.INT64, [1], [1]),
            helper.make_tensor('pick_v', TensorProto.FLOAT, [1, 2], [1.0, 0.0]),
            helper.make_tensor('base', TensorProto.FLOAT, [1, 2], [4.0, -1.5]),
        ],
    )
    # IR 8 pins the file format, so a newer onnx package than onnxruntime still loads.
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid('', 13)], ir_version=8)
    onnx.checker.check_model(model)
    return ort.InferenceSession(model.SerializeToString(), providers=['CPUExecutionProvider'])


def image(encoding, pixels):
    h, w, c = pixels.shape
    return Image(height=h, width=w, encoding=encoding, step=w * c, data=pixels.tobytes())


def test_pilot_contract(session):
    rng = np.random.default_rng(0)
    rgb = rng.integers(0, 256, (480, 640, 3), dtype=np.uint8)
    rgb[:240] = 255  # the top half must not reach the model

    tensor = image_to_tensor(image('rgb8', rgb))
    assert tensor.shape == (1, 3, 66, 200)
    assert tensor.dtype == np.float32
    assert 0.0 <= tensor.min() and tensor.max() <= 1.0
    assert tensor.mean() < 0.6  # the white top half was cropped away

    # The same pixels as bgr8 give the same tensor.
    bgr = np.ascontiguousarray(rgb[..., ::-1])
    assert np.array_equal(image_to_tensor(image('bgr8', bgr)), tensor)

    # A pure red frame puts the red channel in channel 0.
    red = np.zeros((480, 640, 3), dtype=np.uint8)
    red[..., 0] = 255
    assert image_to_tensor(image('rgb8', red))[0, :, 0, 0].tolist() == [1.0, 0.0, 0.0]

    # The output order is [v, w].
    black = image('rgb8', np.zeros((480, 640, 3), dtype=np.uint8))
    v, w = predict(session, black)
    assert (v, w) == pytest.approx((4.0, -1.5))

    # max_v scales v and w by the same factor, so the curvature w / v is kept.
    v, w = predict(session, black, max_v=2.0)
    assert (v, w) == pytest.approx((2.0, -0.75))
    assert predict(session, black, max_v=10.0) == pytest.approx((4.0, -1.5))

    with pytest.raises(ValueError, match='mono8'):
        image_to_tensor(image('mono8', np.zeros((480, 640, 1), dtype=np.uint8)))


def test_committed_model():
    """The committed pilotnet.onnx keeps the contract and gives a finite [v, w]."""
    path = Path(__file__).resolve().parents[1] / 'models' / 'pilotnet.onnx'
    model = ort.InferenceSession(str(path), providers=['CPUExecutionProvider'])
    assert model.get_inputs()[0].shape == [1, 3, 66, 200]
    # A grey road with a red line down the middle, under a light sky.
    frame = np.full((480, 640, 3), 90, dtype=np.uint8)
    frame[:240] = (180, 200, 230)
    frame[240:, 310:330] = (220, 30, 30)
    v, w = predict(model, image('rgb8', frame))
    assert np.isfinite([v, w]).all()
