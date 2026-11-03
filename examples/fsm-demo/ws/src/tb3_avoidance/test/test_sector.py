"""The forward-sector rule of the lab's STEP 1, checked on literal scans."""
import math

from tb3_avoidance.sector import NO_OBSTACLE, min_forward_range

INF = math.inf
NAN = math.nan


def scan(**rays):
    """360 infinite rays, with the given indices set: scan(_0=1.0, _359=0.4)."""
    ranges = [INF] * 360
    for key, value in rays.items():
        ranges[int(key[1:])] = value
    return ranges


def test_the_sector_wraps_around_the_zero_index():
    # 330..359 belong to the sector as much as 0..30 do.
    assert min_forward_range(scan(_359=0.4, _10=0.9)) == 0.4
    assert min_forward_range(scan(_330=0.7)) == 0.7


def test_rays_outside_the_sector_are_ignored():
    # 31 and 329 are the first indices outside the sector.
    assert min_forward_range(scan(_31=0.2, _329=0.2, _180=0.1)) is NO_OBSTACLE


def test_all_infinite_rays_return_the_sentinel():
    assert min_forward_range([INF] * 360) is NO_OBSTACLE
    assert min_forward_range([]) is NO_OBSTACLE


def test_nan_is_ignored_and_never_wins_the_minimum():
    assert min_forward_range(scan(_0=NAN, _5=1.2)) == 1.2
    assert min_forward_range(scan(_0=NAN)) is NO_OBSTACLE
