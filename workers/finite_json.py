"""Non-finite floats spelled as YAML scalars, so a sample with infinite lidar rays stays valid JSON.

json.dumps writes Infinity and NaN, which the Rust reader rejects, and then the observer exits.
The spellings .inf, -.inf and .nan are the ones ros2 topic echo prints.
"""
import math


def finite(value):
    if isinstance(value, float) and not math.isfinite(value):
        return '.nan' if math.isnan(value) else ('.inf' if value > 0 else '-.inf')
    if isinstance(value, dict):
        return {key: finite(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [finite(item) for item in value]
    return value
