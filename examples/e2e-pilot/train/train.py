"""Train PilotNet on the JdeRobot e2e dataset and export pilotnet.onnx (#232).

Run with `pixi run -e train train` from examples/e2e-pilot. The dataset is
untrusted data: this script only decodes its PNG files and its label.csv.

Every image goes through e2e_pilot.pilot.image_to_tensor, the function the
node runs, so training and inference cannot drift. The result is cached once
as uint8 (lossless: the tensor is uint8 / 255), so later epochs and reruns skip
the 50,000 PNG decodes.
"""
import argparse
import hashlib
import json
import sys
import time
from multiprocessing import Pool
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pandas as pd
import torch
from PIL import Image
from torch import nn

# -I drops PYTHONPATH, so find the node's package from this file.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'ws' / 'src' / 'e2e_pilot'))
from e2e_pilot.pilot import image_to_tensor, INPUT_HEIGHT, INPUT_WIDTH  # noqa: E402

SHAPE = (3, INPUT_HEIGHT, INPUT_WIDTH)


def preprocess(path):
    """One PNG to the node's input tensor as uint8 CHW, or None when it is not a 640x480 RGB image."""
    try:
        with Image.open(path) as img:
            if img.size != (640, 480):
                return None
            rgb = np.asarray(img.convert('RGB'))
    except Exception:
        return None
    msg = SimpleNamespace(encoding='rgb8', height=480, width=640, step=640 * 3, data=rgb.tobytes())
    tensor = image_to_tensor(msg)[0]
    pixels = np.rint(tensor * 255.0).astype(np.uint8)
    assert np.array_equal(pixels.astype(np.float32) / 255.0, tensor)
    return pixels


def build_cache(work, paths):
    # The cache name carries a hash of the frame list, so a changed --data set gets its own cache.
    key = hashlib.sha256('\n'.join(map(str, paths)).encode()).hexdigest()[:12]
    inputs = work / f'inputs-{key}.npy'
    ok = work / f'ok-{key}.npy'
    if ok.exists():
        return np.load(inputs, mmap_mode='r'), np.load(ok)
    out = np.lib.format.open_memmap(work / f'inputs-{key}.tmp.npy', 'w+', np.uint8, (len(paths),) + SHAPE)
    good = np.zeros(len(paths), bool)
    start = time.time()
    with Pool() as pool:
        for i, pixels in enumerate(pool.imap(preprocess, paths, chunksize=64)):
            if pixels is not None:
                out[i], good[i] = pixels, True
            if i % 5000 == 0:
                print(f'preprocess {i}/{len(paths)} {time.time() - start:.0f}s', flush=True)
    out.flush()
    del out
    (work / f'inputs-{key}.tmp.npy').rename(inputs)
    np.save(ok, good)
    return np.load(inputs, mmap_mode='r'), good


class PilotNet(nn.Module):
    """NVIDIA PilotNet: 5 conv and 3 dense layers, then the 2 outputs."""

    def __init__(self):
        super().__init__()

        def conv(cin, cout, k, s):
            return [nn.Conv2d(cin, cout, k, s), nn.BatchNorm2d(cout), nn.ELU()]

        self.features = nn.Sequential(
            *conv(3, 24, 5, 2), *conv(24, 36, 5, 2), *conv(36, 48, 5, 2),
            *conv(48, 64, 3, 1), *conv(64, 64, 3, 1), nn.Flatten())
        self.head = nn.Sequential(
            nn.Dropout(0.3), nn.Linear(64 * 1 * 18, 100), nn.ELU(),
            nn.Dropout(0.2), nn.Linear(100, 50), nn.ELU(),
            nn.Linear(50, 10), nn.ELU(), nn.Linear(10, 2))

    def forward(self, x):
        return self.head(self.features(x * 2.0 - 1.0))


class Exported(nn.Module):
    """The trained net with the label scaling undone, so the ONNX outputs raw [v, w]."""

    def __init__(self, net, mean, std):
        super().__init__()
        self.net = net
        self.register_buffer('mean', mean.view(1, 2))
        self.register_buffer('std', std.view(1, 2))

    def forward(self, image):
        return self.net(image) * self.std + self.mean


# A sideways image shift of 1 input pixel (3.2 camera pixels) moves the line as a small yaw
# error does; the sim expert answers 1.5 rad/s per 320 camera pixels of line offset (#232).
SHIFT_PX, W_PER_PX = 15, 1.5 / 100


def augment(x, y):
    """x: float batch in 0-1 on the device; y: raw [v, w]. Returns new tensors."""
    n = x.shape[0]
    flip = torch.rand(n, device=x.device) < 0.5
    x = torch.where(flip.view(n, 1, 1, 1), x.flip(-1), x)
    w = torch.where(flip, -y[:, 1], y[:, 1])  # a mirrored road turns the other way
    # Shift right by s pixels (edges repeated): the line is now right of centre, so steer right (w down).
    s = torch.empty(n, device=x.device).uniform_(-SHIFT_PX, SHIFT_PX).round()
    theta = torch.zeros(n, 2, 3, device=x.device)
    theta[:, 0, 0] = theta[:, 1, 1] = 1.0
    theta[:, 0, 2] = -2.0 * s / INPUT_WIDTH
    grid = nn.functional.affine_grid(theta, list(x.shape), align_corners=False)
    x = nn.functional.grid_sample(x, grid, mode='nearest', padding_mode='border', align_corners=False)
    y = torch.stack([y[:, 0], w - W_PER_PX * s], 1)
    brightness = torch.empty(n, 1, 1, 1, device=x.device).uniform_(0.6, 1.4)
    contrast = torch.empty(n, 1, 1, 1, device=x.device).uniform_(0.8, 1.2)
    tint = torch.empty(n, 3, 1, 1, device=x.device).uniform_(0.92, 1.08)  # small per-channel colour jitter
    mean = x.mean((1, 2, 3), keepdim=True)
    x = ((x - mean) * contrast + mean) * brightness * tint
    return x.clamp(0.0, 1.0), y


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--data', type=Path, action='append', required=True,
                        help='a folder with label.csv (image,v,w) and its images; repeat to add the recorded sim folders')
    parser.add_argument('--work', type=Path, required=True, help='cache, checkpoint and history folder')
    parser.add_argument('--out', type=Path, required=True, help='the ONNX file to write')
    parser.add_argument('--epochs', type=int, default=40)
    parser.add_argument('--batch', type=int, default=256)
    parser.add_argument('--lr', type=float, default=1e-3)
    # The dataset's 6-7 m/s straights end in corners the Harmonic car cannot take from that speed (#232);
    # labels above max_v are scaled down like the node's max_v does, keeping the curvature w / v.
    parser.add_argument('--max-v', type=float, default=5.0, help='scale labels with v above this; 0 keeps them')
    parser.add_argument('--seed', type=int, default=0)
    # Validation holds out every 10th block of frames: the frames are a sequence, neighbours look alike.
    parser.add_argument('--block', type=int, default=1000, help='frames per validation block')
    args = parser.parse_args()

    if not torch.backends.mps.is_available():
        sys.exit('MPS is not available; refusing to train on the CPU (hours). See README.')
    device = torch.device('mps')
    torch.manual_seed(args.seed)
    args.work.mkdir(parents=True, exist_ok=True)

    frames = []
    # A --data folder without label.csv stands for its subfolders that have one (data/sim/<run>).
    folders = []
    for d in args.data:
        folders += [d] if (d / 'label.csv').exists() else sorted(p.parent for p in d.glob('*/label.csv'))
    for folder in folders:
        part = pd.read_csv(folder / 'label.csv', dtype={'image': str, 'v': float, 'w': float})
        if list(part.columns) != ['image', 'v', 'w'] or part.isna().any().any():
            sys.exit(f'{folder}/label.csv must have the columns image,v,w with no empty cell')
        if part.image.str.contains(r'\.\.|^/', regex=True).any():
            sys.exit(f'{folder}/label.csv names a path outside its folder')
        print(f'{folder}: {len(part)} frames', flush=True)
        frames.append(part.assign(image=[folder / p for p in part.image]))
    labels = pd.concat(frames, ignore_index=True)
    inputs, good = build_cache(args.work, list(labels.image))
    print(f'{(~good).sum()} unreadable or non-640x480 images skipped', flush=True)

    index = np.arange(len(labels))
    is_val = (index // args.block) % 10 == 9
    train_idx, val_idx = index[good & ~is_val], index[good & is_val]
    targets = torch.tensor(labels[['v', 'w']].to_numpy(np.float32))
    if args.max_v > 0:
        targets *= (args.max_v / targets[:, :1].abs().clamp(min=args.max_v))
    x_all = torch.from_numpy(np.ascontiguousarray(inputs))  # about 2 GB of uint8 in memory
    # w is normalised with mean 0: flipping makes its distribution symmetric.
    mean = torch.tensor([targets[train_idx, 0].mean().item(), 0.0])
    std = torch.tensor([targets[train_idx, 0].std().item(), targets[train_idx, 1].abs().pow(2).mean().sqrt().item()])
    print(f'train {len(train_idx)}, validation {len(val_idx)}, label mean {mean.tolist()}, std {std.tolist()}', flush=True)
    mean_d, std_d = mean.to(device), std.to(device)

    net = PilotNet().to(device)
    opt = torch.optim.AdamW(net.parameters(), lr=args.lr, weight_decay=1e-4)
    steps = args.epochs * ((len(train_idx) + args.batch - 1) // args.batch)
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, args.lr, total_steps=steps)
    history, best = [], float('inf')

    for epoch in range(1, args.epochs + 1):
        start = time.time()
        net.train()
        total, count = 0.0, 0
        for batch in torch.randperm(len(train_idx)).split(args.batch):
            idx = torch.from_numpy(train_idx)[batch]
            x = x_all[idx].to(device).float() / 255.0
            x, y = augment(x, targets[idx].to(device))
            loss = nn.functional.mse_loss(net(x), (y - mean_d) / std_d)
            opt.zero_grad()
            loss.backward()
            opt.step()
            sched.step()
            total += loss.item() * len(idx)
            count += len(idx)
        net.eval()
        sq, sq_raw = 0.0, torch.zeros(2)
        with torch.no_grad():
            for batch in torch.from_numpy(val_idx).split(1024):
                x = x_all[batch].to(device).float() / 255.0
                y = targets[batch].to(device)
                pred = net(x)
                sq += nn.functional.mse_loss(pred, (y - mean_d) / std_d, reduction='sum').item() / 2
                sq_raw += ((pred * std_d + mean_d - y) ** 2).sum(0).cpu()
        val = sq / len(val_idx)
        rmse_v, rmse_w = (sq_raw / len(val_idx)).sqrt().tolist()
        row = dict(epoch=epoch, train_loss=total / count, val_loss=val, val_rmse_v=rmse_v,
                   val_rmse_w=rmse_w, seconds=time.time() - start)
        history.append(row)
        print(json.dumps(row), flush=True)
        if val < best:
            best = val
            torch.save(net.state_dict(), args.work / 'best.pt')
        (args.work / 'history.json').write_text(json.dumps(history, indent=1))

    net.load_state_dict(torch.load(args.work / 'best.pt', map_location='cpu', weights_only=True))
    model = Exported(net.cpu().eval(), mean, std).eval()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(model, torch.zeros(1, *SHAPE), str(args.out), input_names=['image'],
                      output_names=['cmd'], opset_version=17, dynamo=False)
    import onnx
    onnx.checker.check_model(onnx.load(str(args.out)))
    digest = hashlib.sha256(args.out.read_bytes()).hexdigest()
    best_row = min(history, key=lambda r: r['val_loss'])
    print(f'wrote {args.out} ({args.out.stat().st_size} bytes, sha256 {digest}); '
          f'best epoch {best_row["epoch"]} of {args.epochs}: {json.dumps(best_row)}', flush=True)


if __name__ == '__main__':
    main()
