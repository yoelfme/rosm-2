# W1/W2 reference construction — 2026-10-16

[Issue #40](https://github.com/yoelfme/rosm-2/issues/40) implements the accepted full wheeled reference workload. Both variants completed the 60 s motion program and separate 14 s ramp/collision trials in pinned upstream Harmonic 8.15 / DART 6.13.2. The six final captures pass independent mass/inertia, frame composition, native sample cadence, complete sensor array/cloud layout and scenario contact checks. This is construction evidence. **G4 and all numerical-equivalence/performance claims remain blocked.**

## Provenance and original attempts

The executed capture code and assets are byte-identical to implementation `954f7343b1e7494d6d88af64aad0a5d7bc12ce32`. All six runs originally recorded base `37ce11ce07b08f2784e196a13d570ffc264e1e38` with untracked fixture/scripts; those original source-state files remain unchanged. [source-audit.json](source-audit.json) compares each executed capture input against the committed implementation and verifies that all six loaded observers have SHA-256 `8ff2d2e7b39a77bab6043519764be32a099973b480866c91c4b126e01798bbb4`. This comparison establishes source identity without changing historical Git labels.

The final independent checker is revision `ee26019fe9a98856b237db249bdfda243a538117`. Later checker changes reject missing/resealed samples, omitted artifacts and corrupted sensor orientation; they do not alter the captured simulator inputs or raw data. The archive includes original per-attempt source snapshots and the separately identified final analysis source.

| Original trial | 1 ms truth rows | Full 720×16 scans/clouds | Cloud points checked | Result |
|---|---:|---:|---:|---|
| `W1-motion-102` | 60,000 | 601 | 6,923,520 | Verified construction capture |
| `W2-motion-201` | 60,000 | 601 | 6,923,520 | Verified construction capture |
| `W1-ramp-110` | 14,000 | 141 | 1,624,320 | Verified construction capture |
| `W1-collision-111` | 14,000 | 141 | 1,624,320 | Verified construction capture |
| `W2-ramp-210` | 14,000 | 141 | 1,624,320 | Verified construction capture |
| `W2-collision-211` | 14,000 | 141 | 1,624,320 | Verified construction capture |

The archive also preserves every native failed/aborted attempt:

- `attempt-01`: failed unpause transport request. Original SDF1.9 lidar-noise and Contact-topic configuration warnings remain visible.
- `attempt-02`: deliberate 4000-step abort; the Contact topic was still incorrectly placed. It is not a construction pass.
- `W1-motion-101`: complete 60 s run rejected by the independent frame check because generic ECM pose composition can retain a cached model pose during stops. The fix requests fresh nonphysical reporting frames from the real Physics backend. The full failed run remains intact.

## Full observations and limits

The fixtures retain all accepted 720 planar and 720×16 multilayer ranges, complete point-cloud bytes, 200 Hz IMU data, 50 Hz odometry/TF/joint data, and original native Contact/clock messages. Unique active stamps show 10 Hz scans/clouds, 50 Hz odometry/TF/joints, 1000 Hz native clock, and 200 Hz IMU apart from its separately reported first 1 ms startup sample. Native contact publication is event-driven and can reach 1000 Hz, despite nominal contact sensor update_rate 50; empty observations are preserved in every 1 ms truth row. Paused zero-stamp messages are counted separately. The profile freezes the proposed ROS-output sampling/conversion mapping; this ticket is not a product bridge qualification.

Each cloud has 720 columns × 16 rows, 32 byte stride, FLOAT32 x/y/z at offsets 0/4/8, intensity at 16 and UINT16 ring at 24. All 20,344,320 cloud points across the six successful trials were checked for complete data and ring ordering, with corresponding native range samples retained. IEEE positive/negative infinity, NaN and finite endpoint classes are counted explicitly. These runs observed positive infinity and some finite maxima, but no negative infinity, NaN or finite minimum; absent classes are not claimed as tested boundary behavior.

The declared front sliding support and chassis geometry can pitch under acceleration and produce chassis-ground contact. The free-motion runs had no contact with boxes, ramp or obstacle. Separate ramp and obstacle trials did produce their intended contacts. Motion, stop velocity, slip, penetration and the independent ray/box geometry residuals are descriptive; no engineering tolerance or numerical-equivalence pass is invented. Raw force/normal vectors retain upstream world basis, but their signed assignment to the reported collision pair is unavailable. Torque and direct solver impulse are unavailable; summed raw force×dt is not net robot impulse.

There is one motion, one ramp and one collision trial per variant, with no simulation warmup removed from these construction transients. This is not the later 10-seed-plus-3-repeat calibration pilot. Process/per-producer CPU attribution, native performance, an independent LAN peer and candidate fidelity are unassessed. The reference uses software Ogre2 rendering in a network-disabled Linux container. Every accepted sensor remains full size and noise-enabled.

## Obtain and verify the complete archive

The 628-member archive is stored in a **private, unpublished draft release**, to preserve complete observations without adding ~646 MiB of generated binary evidence to Git history. Downloading a draft asset requires authenticated repository write permission. This storage choice is not a public release or a release-gate approval.

- [Private draft release](https://github.com/yoelfme/rosm-2/releases/tag/untagged-4cc52d6d158a73b06270); asset ID `646413516`.
- Release tag: `phase1-development-evidence-20261016`; release ID 414625283.
- Exact asset name: `issue40-wheeled-reference-d9e109c397b84958.tar`.
- Size: `677007360` bytes.
- SHA-256: `d9e109c397b84958b7f27f0329531e83c066f678bd8f99241319413200d4f88c`.
- [Archive metadata](archive.json), [complete member index](archive-index.json), [local read-back audit](archive-audit.json), [authenticated download verification](download-verification.json), [source identity audit](source-audit.json).

```sh
mkdir -p /tmp/rosm-wheeled-evidence
# Authenticated repository write access is required for this draft asset.
gh api -H 'Accept: application/octet-stream' \
  repos/yoelfme/rosm-2/releases/assets/646413516 \
  > /tmp/rosm-wheeled-evidence/issue40-wheeled-reference-d9e109c397b84958.tar
shasum -a256 /tmp/rosm-wheeled-evidence/issue40-wheeled-reference-d9e109c397b84958.tar
tar -xf /tmp/rosm-wheeled-evidence/issue40-wheeled-reference-d9e109c397b84958.tar \
  -C /tmp/rosm-wheeled-evidence
python3 scripts/wheeled-reference/check.py /tmp/rosm-wheeled-evidence/W1-motion-102
python3 scripts/wheeled-reference/check.py /tmp/rosm-wheeled-evidence/W2-motion-201
ROSM_WHEELED_TRIAL=/tmp/rosm-wheeled-evidence/W2-ramp-210 \
  python3 scripts/wheeled-reference/test_cli.py
```

The independent authenticated download matched the provider digest and archive SHA-256; all 628 original members and 115 decoded gzip streams matched the committed index. The archive preserves original gzip member bytes, including failed captures. Every member was read back and checked against its recorded size/SHA-256; the committed index additionally gives exact decoded hashes for JSON gzip streams. The [compression study](compression-study.json) measured 147.5 MB of representative gzip data becoming 107.0 MB of xz, at 413.6 s CPU time. That 27.5% saving would still leave a large artifact and would replace original compressed bytes, so the published archive retains the originals.

For a fresh authenticated download plus every-member verification without extracting paths, use the audited helper (choose a new result path):

```sh
python3 docs/validation/wheeled-reference-2026-10-16/verify-download.py \
  docs/validation/wheeled-reference-2026-10-16/archive.json \
  docs/validation/wheeled-reference-2026-10-16/archive-index.json \
  /tmp/wheeled-download-verification.json
```

The logical release tag is recorded above; the exact asset API download is the retrieval path actually verified for this unpublished draft.

## Reproduce

Use the [capture/check guide](../../../scripts/wheeled-reference/README.md). The exact pinned image and isolated process/environment commands are inside each attempt; the generator uses only project-owned CC0 primitive assets.

```sh
python3 scripts/wheeled-reference/generate.py fixtures/reference/wheeled
python3 scripts/wheeled-reference/run.py --output .reference/new-W1-motion --variant W1 --case motion --seed 102
python3 scripts/wheeled-reference/run.py --output .reference/new-W2-motion --variant W2 --case motion --seed 201
python3 scripts/wheeled-reference/run.py --output .reference/new-W1-ramp --variant W1 --case ramp --seed 110
python3 scripts/wheeled-reference/run.py --output .reference/new-W1-collision --variant W1 --case collision --seed 111
python3 scripts/wheeled-reference/run.py --output .reference/new-W2-ramp --variant W2 --case ramp --seed 210
python3 scripts/wheeled-reference/run.py --output .reference/new-W2-collision --variant W2 --case collision --seed 211
```

Run each trial in its own new directory and one world at a time. The retained [four public-seam tests](final-tests.log) pass, including resealed missing-IMU, omitted-artifact and wrong-orientation negatives. Original red observations are in [checker-red.log](checker-red.log), [inventory-red.log](inventory-red.log), and [orientation-red.log](orientation-red.log). Python compilation, fixture regeneration, input-lock checks and `git diff --check` also pass. Native execution is not implied by a skipped default test; these results use the actual retained upstream captures.
