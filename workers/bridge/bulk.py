"""The ROS side of a bulk ring (#213, spec #184): the read-only map of the
ring the session created and named in bridge.json, the bytes of a leased
buffer, and the release that rides the next exchange back on the same
mapping. No rclpy here, so scripts/test_bridge_bulk.py drives it with a
fake producer."""
import ctypes
import mmap
import os

from common import historical


class Ring:
    def __init__(self, name, mapping):
        self.max_bytes = mapping['bulk']['max_bytes']
        length = mapping['bulk']['buffers']*self.max_bytes
        libc = ctypes.CDLL(None, use_errno=True)
        libc.shm_open.argtypes = [ctypes.c_char_p, ctypes.c_int]  # Darwin ARM64 variadic mode argument
        fd = libc.shm_open(name.encode(), os.O_RDONLY)
        if fd < 0:
            raise OSError(ctypes.get_errno(), f'bulk ring {name} of mapping {mapping["id"]}')
        try:
            size = os.fstat(fd).st_size
            if not length <= size <= length+mmap.PAGESIZE:
                raise ValueError(f'bulk ring {name} holds {size} bytes, not the mapping\'s buffers*max_bytes {length}')
            self.memory = mmap.mmap(fd, length, access=mmap.ACCESS_READ)
        finally:
            os.close(fd)

    def read(self, descriptor):
        """The leased buffer's bytes; the descriptor passed the exchange check."""
        start = descriptor['index']*self.max_bytes
        return self.memory[start:start+descriptor['length']]


def consume(packet, generation, counters, publish):
    """The ROS side of one bulk sample that passed the exchange check (#216):
    a historical one (an earlier run generation) is counted and not
    published, any other is published and counted; either way its lease goes
    back as the release this returns, for the next exchange."""
    if historical(packet['data'], generation):
        counters['historical'] += 1
    else:
        publish(packet)
        counters['published'] += 1
    return release(packet)


def release(packet):
    """The release of a sample's lease, sequenced like the sample and
    unstamped: the native refuses an unknown or duplicate one."""
    return {'mapping': packet['mapping'], 'sequence': packet['sequence'], 'stamp_ns': None,
            'data': {'index': packet['data']['index'], 'lease': packet['data']['lease']}}
