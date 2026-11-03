#!/bin/zsh
# Record expert frames in the simulation for train.py (#232).
# usage, from examples/e2e-pilot after a Build: pixi run record-sim <circuit> <expert|noisy|dagger> [noise rad/s] [seed] [model.onnx]
# Starts a headless gz server with <circuit>.json's world and car pose, drives the car with
# train/record_sim.py and writes data/sim/<circuit>-<mode>-<seed>/{label.csv,frames/}.
set -e
C=$1; MODE=$2; NOISE=${3:-0.4}; SEED=${4:-0}
SH=$PWD/ws/.rosm/install/share/f1_assets
OUT=data/sim/$C-$MODE-$SEED
[ -f $SH/worlds/$C.world ] || { echo "no $SH/worlds/$C.world: Build the workspace first" >&2; exit 1; }
rm -rf $OUT; mkdir -p $OUT
POSE=$(python3 -I -c "import json,sys;m=json.load(open(sys.argv[1]))['models'][0]['pose'];p,q=m['position'],m['orientation'];print(f'position: {{x: {p[0]} y: {p[1]} z: {p[2]}}} orientation: {{x: {q[0]} y: {q[1]} z: {q[2]} w: {q[3]}}}')" $C.json)
export OGRE2_RESOURCE_PATH=$CONDA_PREFIX/lib/OGRE-Next GZ_RENDERING_RESOURCE_PATH=$CONDA_PREFIX/share/gz/gz-rendering8 \
  GZ_SIM_SYSTEM_PLUGIN_PATH=$CONDA_PREFIX/lib/gz-sim-8/plugins GZ_SIM_RESOURCE_PATH=$SH/models GZ_PARTITION=record-sim-$$ GZ_IP=127.0.0.1
gz sim -s -r $SH/worlds/$C.world > $OUT/server.log 2>&1 &
SERVER=$!
trap "kill $SERVER 2>/dev/null" EXIT
sleep 12
gz service -s /world/default/create --reqtype gz.msgs.EntityFactory --reptype gz.msgs.Boolean --timeout 30000 \
  --req "sdf_filename: \"$SH/models/f1/f1.urdf\" name: \"f1\" pose: {$POSE}" > /dev/null
python3 -I train/record_sim.py $OUT $MODE $NOISE $SEED $5
