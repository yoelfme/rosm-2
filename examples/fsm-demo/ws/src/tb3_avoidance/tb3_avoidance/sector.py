"""The forward sector of a LaserScan: ±30° around index 0 (the lab's STEP 1)."""
import math

# Returned when no ray in the sector is finite: "no obstacle", like the lab.
NO_OBSTACLE = math.inf


def min_forward_range(ranges):
    """The nearest finite ray among indices 0..30 and 330..359, or NO_OBSTACLE.

    `inf` (nothing within range_max) and `nan` are dropped before `min`, which
    would otherwise return nan silently. Index arithmetic as in the lab's node.
    """
    n = len(ranges)
    front = list(range(0, min(31, n))) + list(range(max(n - 30, 0), n))
    finite = [ranges[i] for i in front if math.isfinite(ranges[i])]
    return min(finite) if finite else NO_OBSTACLE
