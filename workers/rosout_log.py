"""/rosout messages as log lines for the window (#154).

Each rcl_interfaces/msg/Log becomes one log with its own stamp, the logger
name as node, the level word and the text. ROSM-2's own observer lines are
left out. At most WINDOW_LINES are sent per wall second, so a chatty node
cannot stall the observer's control channel; the next sent line counts the
skipped ones.
"""
LEVELS = {10: 'DEBUG', 20: 'INFO', 30: 'WARN', 40: 'ERROR', 50: 'FATAL'}
WINDOW_NS = 1_000_000_000
WINDOW_LINES = 100
# shortcut: longer text and names are cut to keep a frame under 64 KiB, even
# at 12 JSON bytes a character; send them in parts if full text is needed.
TEXT_CHARS = 4000
NAME_CHARS = 256


class RosoutLog:
    def __init__(self, own_prefix):
        self.own_prefix = own_prefix
        self.window_start = None
        self.sent = 0
        self.dropped = 0

    def log(self, message, wall_ns):
        """The log for one /rosout message, or None when it is left out."""
        if message.name.startswith(self.own_prefix):
            return None
        if self.window_start is None or wall_ns-self.window_start >= WINDOW_NS:
            self.window_start, self.sent = wall_ns, 0
        if self.sent >= WINDOW_LINES:
            self.dropped += 1
            return None
        self.sent += 1
        log = {'stamp_ns': message.stamp.sec*1_000_000_000+message.stamp.nanosec,
               'node': message.name[:NAME_CHARS], 'severity': LEVELS.get(message.level, str(message.level)),
               'text': message.msg[:TEXT_CHARS], 'dropped': self.dropped}
        self.dropped = 0
        return log
