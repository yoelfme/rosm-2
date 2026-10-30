"""The observer's side of the Image preview ring (#227): the ring the window
created and named in the sample request, mapped read-write, with the lease
rule of the scene frame ring and the bridge bulk ring (#213): a leased buffer
is never overwritten, a frame that finds no free buffer is dropped and
counted, and an unknown or duplicate release is refused."""
import ctypes
import mmap
import os


class PreviewRing:
    def __init__(self, ring):
        self.name, self.buffers, self.max_bytes = ring['name'], ring['buffers'], ring['max_bytes']
        length = self.buffers*self.max_bytes
        libc = ctypes.CDLL(None, use_errno=True)
        libc.shm_open.argtypes = [ctypes.c_char_p, ctypes.c_int]  # Darwin ARM64 variadic mode argument
        fd = libc.shm_open(self.name.encode(), os.O_RDWR)
        if fd < 0:
            raise OSError(ctypes.get_errno(), f'preview ring {self.name}')
        try:
            size = os.fstat(fd).st_size
            if not length <= size <= length+mmap.PAGESIZE:
                raise ValueError(f'preview ring {self.name} holds {size} bytes, not buffers*max_bytes {length}')
            self.memory = mmap.mmap(fd, length)
        finally:
            os.close(fd)
        self.leases = {}  # index -> lease
        self.last_lease = 0
        self.dropped = 0

    def write(self, data):
        """Lease a free buffer and copy `data` into it; None when every buffer is leased."""
        if len(data) > self.max_bytes:
            raise ValueError(f'image_too_large: a frame of {len(data)} bytes exceeds the preview buffer of {self.max_bytes}')
        index = next((i for i in range(self.buffers) if i not in self.leases), None)
        if index is None:
            self.dropped += 1
            return None
        start = index*self.max_bytes
        self.memory[start:start+len(data)] = data
        self.last_lease += 1
        self.leases[index] = self.last_lease
        return index, self.last_lease

    def release(self, index, lease):
        if self.leases.get(index) != lease:
            raise ValueError(f'unknown or duplicate preview release {index}/{lease}')
        del self.leases[index]
