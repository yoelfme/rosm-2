#!/usr/bin/env python3
"""Prepare project-reference assets. Does not edit or execute the student's FSM."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import urllib.request

COURSE = "2f01664321ba9a90516ee93c12f6a9afd1acead8"
BURGER = "45633014a14e8f438495b532a723e4ad45cbbd31"
ARCHIVES = {
    "course": (f"https://codeload.github.com/Invimann/robotica-PIA/tar.gz/{COURSE}",
               "ebe06b614909a7a7e6448b2b2b99dbbcd705cfc9ba45328f7c95f0029bb11c25"),
    "burger": (f"https://codeload.github.com/ROBOTIS-GIT/turtlebot3_simulations/tar.gz/{BURGER}",
               "8ddfa839bb77c6b6c31af7be81b7a78044333e75700ae05cbfafc112a5932a18"),
}


def prepare(root):
    sources = root / "sources"
    sources.mkdir(parents=True, exist_ok=True)
    for name, (url, digest) in ARCHIVES.items():
        archive = sources / f"{name}.tar.gz"
        if not archive.exists():
            urllib.request.urlretrieve(url, archive)
        assert hashlib.sha256(archive.read_bytes()).hexdigest() == digest, archive
        with tarfile.open(archive) as source:
            source.extractall(sources, filter="data")
    course = sources / f"robotica-PIA-{COURSE}" / "fsm_demo"
    models = sources / f"turtlebot3_simulations-{BURGER}" / "turtlebot3_gazebo" / "models"
    worlds = root / "worlds"
    worlds.mkdir(exist_ok=True)
    for name in ("empty", "obstacles", "corridor"):
        original = (course / "worlds" / f"{name}.sdf").read_text()
        # Preserve source physics, geometry, noise, rates and contact declarations.
        # IMU is an accepted reference extension; inline inclusion removes a wall-time
        # spawn delay and makes the initial pose present before stepping simulation.
        extension = f'''
    <plugin filename="gz-sim-imu-system" name="gz::sim::systems::Imu"/>
    <include>
      <uri>model://turtlebot3_burger</uri>
      <name>turtlebot3_burger</name>
      <pose>0 0 0.01 0 0 0</pose>
    </include>
'''
        (worlds / f"{name}.sdf").write_text(original.replace("</world>", extension + "</world>"))
    description = Path("/opt/ros/jazzy/share/turtlebot3_description/urdf/turtlebot3_burger.urdf")
    shutil.copyfile(description, root / "burger.source.urdf")
    expanded = subprocess.check_output(['/opt/ros/jazzy/bin/xacro', str(description), 'namespace:='], text=True)
    (root / "burger.urdf").write_text(expanded)
    manifest = {"course_commit": COURSE, "burger_commit": BURGER,
                "archives": ARCHIVES, "models": str(models), "sha256": {}}
    for directory in (course, models, worlds):
        for path in sorted(directory.rglob("*")):
            if path.is_file():
                manifest["sha256"][str(path.relative_to(root))] = hashlib.sha256(path.read_bytes()).hexdigest()
    manifest["sha256"]["burger.source.urdf"] = hashlib.sha256(description.read_bytes()).hexdigest()
    manifest["sha256"]["burger.urdf"] = hashlib.sha256(expanded.encode()).hexdigest()
    manifest['description_adaptation'] = 'xacro expansion with namespace empty; geometry unchanged'
    (root / "assets.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return manifest


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    args = parser.parse_args()
    print(json.dumps(prepare(args.root), indent=2))
