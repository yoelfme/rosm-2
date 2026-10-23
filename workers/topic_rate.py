"""The selected topic's rate over a sliding wall window (#157).

Each arrival and each delivered preview is kept with its wall time and the
latest /clock time, or None when /clock is not published. The rate is against
/clock when the latest arrival has a /clock time, else against wall time. A
window without two distinct stamps has no rate, never an infinite one (#104).
"""
from collections import deque

WINDOW_NS = 2_000_000_000


class TopicRate:
    def __init__(self, window_ns=WINDOW_NS):
        self.window_ns = window_ns
        self.arrivals = deque()
        self.previews = deque()

    def _add(self, stamps, wall_ns, sim_ns):
        stamps.append((wall_ns, sim_ns))
        self._drop(wall_ns)

    def _drop(self, wall_ns):
        for kept in (self.arrivals, self.previews):
            while kept and kept[0][0] < wall_ns-self.window_ns:
                kept.popleft()

    def arrived(self, wall_ns, sim_ns):
        self._add(self.arrivals, wall_ns, sim_ns)

    def previewed(self, wall_ns, sim_ns):
        self._add(self.previews, wall_ns, sim_ns)

    def report(self, now_ns=None):
        # A report at now_ns drops what is older than the window, so a stopped publisher has no rate.
        if now_ns is not None:
            self._drop(now_ns)
        sim = bool(self.arrivals) and self.arrivals[-1][1] is not None
        column = 1 if sim else 0
        def hz(kept):
            stamps = [s[column] for s in kept if s[column] is not None]
            if len(stamps) < 2 or stamps[-1] <= stamps[0]:
                return None
            return round((len(stamps)-1)*1e9/(stamps[-1]-stamps[0]), 3)
        return {'hz': hz(self.arrivals), 'clock': 'sim' if sim else 'wall', 'preview_hz': hz(self.previews)}
