#!/usr/bin/env python3
"""The bulk ring's ROS side without ROS (#213, spec #184): the exchange check
refuses a descriptor whose fields disagree by name, and a fake producer's
scan with infinite ranges comes out of the leased buffer as 360 float32
ranges with the infinities intact, then the lease goes back and the
producer holds none."""
import array
import ctypes
import json
import math
import mmap
import os
import runpy
import sys
import time
import unittest
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root/'workers/bridge'))  # bulk.py imports common
common = runpy.run_path(str(root/'workers/bridge/common.py'))
convert = runpy.run_path(str(root/'workers/bridge/convert.py'))
bulk = runpy.run_path(str(root/'workers/bridge/bulk.py'))
MAPPING = {'id': 'scan', 'kind': 'laser_scan', 'gz_topic': '/bridge/scan', 'ros_topic': '/scan', 'frame_id': 'lidar',
           'bulk': {'buffers': 3, 'max_bytes': 4096}, 'qos': {'reliability': 'best_effort', 'depth': 4}}
IDENTITY = {'context_id': 'ctx', 'context_generation': 1, 'run': {'id': 'r', 'generation': 1}}
IMAGE = {'id': 'image', 'kind': 'image', 'gz_topic': '/bridge/image', 'ros_topic': '/camera/image_raw', 'frame_id': 'camera',
         'bulk': {'buffers': 3, 'max_bytes': 4096}, 'qos': {'reliability': 'reliable', 'depth': 4}}


CLOUD = {'id': 'points', 'kind': 'point_cloud2', 'gz_topic': '/bridge/scan/points', 'ros_topic': '/points', 'frame_id': None,
         'bulk': {'buffers': 3, 'max_bytes': 4096}, 'qos': {'reliability': 'best_effort', 'depth': 4}}
FIELDS = [{'name': n, 'offset': o, 'datatype': 7, 'count': 1} for n, o in (('x', 0), ('y', 4), ('z', 8))]


def cloud_descriptor(**changes):
    d = {'index': 0, 'length': 2*3*16, 'lease': 1, 'kind': 'point_cloud2', 'shape': [2, 3], 'encoding': 'bytes', 'stride': 16,
         'frame': 'lidar_post::post::lidar', 'generation': 1, 'fields': FIELDS, 'row_step': 48, 'is_dense': True, 'is_bigendian': False}
    d.update(changes)
    return d


def descriptor(**changes):
    d = {'index': 0, 'length': 2880, 'lease': 1, 'kind': 'laser_scan', 'shape': [2, 360], 'encoding': 'float32', 'stride': 4,
         'frame': 'lidar_link', 'generation': 1, 'angle_min': 0.0, 'angle_max': 6.28, 'angle_increment': 0.0175,
         'time_increment': 0.0, 'scan_time': 0.0, 'range_min': 0.08, 'range_max': 8.0}
    d.update(changes)
    return d


def image_descriptor(**changes):
    d = {'index': 0, 'length': 4*3*8, 'lease': 1, 'kind': 'image', 'shape': [3, 4], 'encoding': 'rgb8', 'stride': 32,
         'frame': 'camera_link', 'generation': 1}
    d.update(changes)
    return d


def protocol():
    p = common['Protocol'].__new__(common['Protocol'])
    p.identity = IDENTITY
    p.mappings = {'scan': MAPPING, 'image': IMAGE, 'points': CLOUD}
    p.received_sequence = {}
    p.received_stamp = {}
    return p


def packet(data, stamp_ns=1_200_000_000, sequence=1, mapping='scan'):
    return {'version': 1, 'identity': IDENTITY, 'mapping': mapping, 'sequence': sequence, 'stamp_ns': stamp_ns, 'data': data}


class DescriptorCheck(unittest.TestCase):
    def test_a_descriptor_in_agreement_passes_on_the_ros_side(self):
        self.assertEqual(protocol().validate(packet(descriptor()), ('laser_scan',))['id'], 'scan')

    def test_a_descriptor_whose_fields_disagree_is_refused_by_name(self):
        for changes, named in [({'length': 2879}, 'length'), ({'shape': [2, 359]}, 'length'), ({'shape': [3, 360]}, 'shape'),
                               ({'stride': 8}, 'stride'), ({'index': 3}, 'index'), ({'length': 8192, 'shape': [2, 1024]}, 'max_bytes'),
                               ({'generation': 2}, 'generation'), ({'kind': 'imu'}, 'kind'), ({'angle_max': float('inf')}, 'angle_max')]:
            with self.assertRaises(ValueError) as refused:
                protocol().validate(packet(descriptor(**changes)), ('laser_scan',))
            self.assertIn(named, str(refused.exception), changes)

    def test_an_image_descriptor_is_checked_against_its_encoding_and_an_unknown_one_is_refused_by_name(self):
        self.assertEqual(protocol().validate(packet(image_descriptor(), mapping='image'), ('image',))['id'], 'image')
        for changes, named in [({'encoding': 'R_FLOAT16'}, 'R_FLOAT16'), ({'encoding': 'mono8', 'stride': 2, 'length': 6}, 'stride'), ({'stride': 11}, 'stride'),
                               ({'length': 95}, 'length'), ({'shape': [3, 4, 3]}, 'shape'), ({'shape': [0, 4]}, 'shape'),
                               ({'kind': 'laser_scan'}, 'kind'), ({'generation': 2}, 'generation'), ({'index': 3}, 'index'),
                               ({'length': 8192, 'shape': [256, 8]}, 'max_bytes')]:
            with self.assertRaises(ValueError) as refused:
                protocol().validate(packet(image_descriptor(**changes), mapping='image'), ('image',))
            self.assertIn(named, str(refused.exception), changes)
        with self.assertRaises(ValueError):
            protocol().validate(packet(descriptor(), mapping='image'), ('image',))  # a scan descriptor on the image mapping

    def test_a_point_cloud_descriptor_is_checked_against_its_fields_and_row_step(self):
        self.assertEqual(protocol().validate(packet(cloud_descriptor(), mapping='points'), ('point_cloud2',))['id'], 'points')
        for changes, named in [({'length': 95}, 'length'), ({'row_step': 47}, 'row_step'), ({'stride': 11}, 'stride'),
                               ({'fields': [dict(FIELDS[0], datatype=9)]}, 'fields'), ({'fields': [dict(FIELDS[2], offset=16)]}, 'fields'),
                               ({'is_dense': 1}, 'is_dense'), ({'encoding': 'float32'}, 'encoding'), ({'kind': 'image'}, 'kind')]:
            with self.assertRaises(ValueError) as refused:
                protocol().validate(packet(cloud_descriptor(**changes), mapping='points'), ('point_cloud2',))
            self.assertIn(named, str(refused.exception), changes)

    def test_an_image_release_rides_back_like_a_scan_s(self):
        p = protocol()
        self.assertEqual(p.validate(packet({'index': 1, 'lease': 4}, stamp_ns=None, mapping='image'), ('twist', 'bulk_release'))['id'], 'image')

    def test_a_release_rides_back_unstamped_on_the_same_mapping(self):
        p = protocol()
        self.assertEqual(p.validate(packet({'index': 0, 'lease': 1}, stamp_ns=None), ('twist', 'bulk_release'))['id'], 'scan')
        with self.assertRaises(ValueError):
            p.validate(packet({'index': 0, 'lease': 2}, stamp_ns=5, sequence=2), ('twist', 'bulk_release'))
        with self.assertRaises(ValueError):
            protocol().validate(packet(descriptor()), ('twist', 'bulk_release'))


class FakeProducer:
    """A ring as the session creates it and the native fills it, with the
    native's full-ring policy (#215): a leased buffer is never written; a
    best-effort mapping drops the newest sample and counts it, a reliable one
    faults after `fault_after` consecutive full rings, counted only once the
    ring has been released once."""
    def __init__(self, buffers=3, reliability='best_effort', fault_after=32):
        self.libc = ctypes.CDLL(None, use_errno=True)
        self.libc.shm_open.argtypes = [ctypes.c_char_p, ctypes.c_int]  # Darwin variadic mode argument
        self.libc.shm_unlink.argtypes = [ctypes.c_char_p]
        self.name = f'/rbt{os.getpid():x}{time.time_ns() & 0xffffff:x}'
        fd = self.libc.shm_open(self.name.encode(), os.O_CREAT | os.O_EXCL | os.O_RDWR, ctypes.c_uint(0o600))
        if fd < 0:
            raise OSError(ctypes.get_errno(), 'shm_open')
        os.ftruncate(fd, buffers*4096)
        self.memory = mmap.mmap(fd, buffers*4096, access=mmap.ACCESS_WRITE)
        os.close(fd)
        self.leases = {}
        self.next_lease = 0
        self.reliability, self.fault_after = reliability, fault_after
        self.dropped = self.full = 0
        self.released = False

    def write(self, index, ranges, intensities):
        if index in self.leases:
            self.dropped += 1
            if not self.released:
                return None  # the startup window: the consumer has not released yet
            self.full += 1
            if self.reliability == 'reliable' and self.full >= self.fault_after:
                raise RuntimeError(f'reliable bulk ring saturated: scan after {self.full} consecutive full rings; evidence /tmp/bridge')
            return None
        self.full = 0
        values = array.array('f', ranges + intensities)
        self.memory[index*4096:index*4096+len(values)*4] = values.tobytes()
        self.next_lease += 1
        self.leases[index] = self.next_lease
        return descriptor(index=index, lease=self.next_lease, length=len(values)*4, shape=[2, len(ranges)])

    def release(self, data):
        if self.leases.get(data['index']) != data['lease']:
            raise ValueError('invalid bulk lease release')
        del self.leases[data['index']]
        self.released = True

    def close(self):
        self.memory.close()
        self.libc.shm_unlink(self.name.encode())


class RoundTrip(unittest.TestCase):
    def test_a_scan_with_infinite_ranges_comes_out_as_360_float32_ranges_and_the_lease_returns(self):
        producer = FakeProducer()
        try:
            ranges = [float('inf')]*360
            ranges[10] = 1.5
            ranges[11] = 1.25
            sample = packet(producer.write(1, ranges, [0.0]*360))
            ring = bulk['Ring'](producer.name, MAPPING)
            producer.libc.shm_unlink(producer.name.encode())  # both peers mapped
            p = protocol()
            self.assertEqual(p.validate(sample, ('laser_scan',))['id'], 'scan')
            message = convert['laser_scan'](MAPPING, sample, ring.read(sample['data']))
            self.assertEqual(message['header'], {'stamp': {'sec': 1, 'nanosec': 200000000}, 'frame_id': 'lidar'})
            self.assertEqual((message['angle_min'], message['angle_max'], message['range_max']), (0.0, 6.28, 8.0))
            self.assertEqual(message['ranges'].typecode, 'f')
            self.assertEqual(len(message['ranges']), 360)
            self.assertEqual(sum(1 for r in message['ranges'] if math.isinf(r)), 358)
            self.assertEqual((message['ranges'][10], message['ranges'][11]), (1.5, 1.25))
            self.assertEqual(len(message['intensities']), 360)
            self.assertEqual(len(producer.leases), 1)
            release = bulk['release'](sample)
            self.assertEqual(release, {'mapping': 'scan', 'sequence': 1, 'stamp_ns': None, 'data': {'index': 1, 'lease': 1}})
            json.dumps(release, allow_nan=False)
            producer.release(release['data'])
            self.assertEqual(len(producer.leases), 0)
            with self.assertRaises(ValueError):
                producer.release(release['data'])
        finally:
            producer.close()

    def test_an_rgb8_and_a_mono8_image_come_out_of_the_buffer_with_their_shape_and_bytes(self):
        producer = FakeProducer()
        try:
            ring = bulk['Ring'](producer.name, IMAGE)
            producer.libc.shm_unlink(producer.name.encode())
            for encoding, bpp in (('rgb8', 3), ('mono8', 1)):
                pixels = bytes(range(4*3*bpp))
                producer.memory[0:len(pixels)] = pixels
                sample = packet(image_descriptor(encoding=encoding, stride=4*bpp, length=len(pixels)), mapping='image')
                protocol().validate(sample, ('image',))
                message = convert['image'](IMAGE, sample, ring.read(sample['data']))
                self.assertEqual(message['header'], {'stamp': {'sec': 1, 'nanosec': 200000000}, 'frame_id': 'camera'})
                self.assertEqual((message['height'], message['width'], message['encoding'], message['is_bigendian'], message['step']),
                                 (3, 4, encoding, 0, 4*bpp))
                self.assertEqual(message['data'].typecode, 'B')
                self.assertEqual(message['data'].tobytes(), pixels)
                self.assertEqual(bulk['release'](sample)['data'], {'index': 0, 'lease': 1})
        finally:
            producer.close()

    def test_a_point_cloud_comes_out_of_the_buffer_with_its_fields_and_the_header_frame(self):
        producer = FakeProducer()
        try:
            ring = bulk['Ring'](producer.name, CLOUD)
            producer.libc.shm_unlink(producer.name.encode())
            points = bytes(range(96))
            producer.memory[0:96] = points
            sample = packet(cloud_descriptor(), mapping='points')
            protocol().validate(sample, ('point_cloud2',))
            message = convert['point_cloud2'](CLOUD, sample, ring.read(sample['data']))
            self.assertEqual(message['header'], {'stamp': {'sec': 1, 'nanosec': 200000000}, 'frame_id': 'lidar_post::post::lidar'})
            self.assertEqual((message['height'], message['width'], message['point_step'], message['row_step'], message['is_dense'], message['is_bigendian']),
                             (2, 3, 16, 48, True, False))
            self.assertEqual(message['fields'], FIELDS)
            self.assertEqual(message['data'].tobytes(), points)
        finally:
            producer.close()

    def test_a_sample_from_before_reset_is_discarded_and_counted_and_its_lease_returns_unpublished(self):
        """The run generation in the descriptor (#216, spec #184 story 7): a
        sample of an earlier generation than the session's is historical,
        which the ROS side counts in `historical` and releases without publishing;
        a newer or malformed one is still refused by name. ros.py's publish()
        hands each sample to bulk.consume(), driven here with a fake publisher."""
        producer = FakeProducer()
        try:
            ring = bulk['Ring'](producer.name, MAPPING)
            producer.libc.shm_unlink(producer.name.encode())
            historical = packet(dict(producer.write(0, [float('inf')]*360, [0.0]*360), generation=0), stamp_ns=9_000_000_000)
            fresh = packet(producer.write(1, [1.0]*360, [0.0]*360), stamp_ns=200_000_000, sequence=2)
            p = protocol()
            counters = {'published': 0, 'historical': 0}
            published, outgoing = [], []
            for sample in (historical, fresh):
                mapping = p.validate(sample, ('laser_scan',))
                outgoing.append(bulk['consume'](sample, IDENTITY['run']['generation'], counters,
                                                lambda s: published.append(convert['laser_scan'](mapping, s, ring.read(s['data'])))))
            self.assertEqual(counters, {'published': 1, 'historical': 1})
            self.assertEqual([m['ranges'][0] for m in published], [1.0])
            # The historical sample's earlier-generation stamp bounds nothing: the fresh one at 0.2 s passed.
            self.assertEqual([r['data'] for r in outgoing], [{'index': 0, 'lease': 1}, {'index': 1, 'lease': 2}])
            for release in outgoing:
                producer.release(release['data'])
            self.assertEqual(len(producer.leases), 0)
            with self.assertRaises(ValueError):
                p.validate(historical, ('laser_scan',))  # a replay of the discarded sample is a replay
            with self.assertRaises(ValueError) as refused:
                p.validate(packet(descriptor(generation=2), sequence=3), ('laser_scan',))
            self.assertIn('generation', str(refused.exception))
            self.assertIn('`historical`', (root/'docs/development/bridge.md').read_text(), 'bridge.md names the historical counter')
        finally:
            producer.close()

    def test_a_ring_whose_length_disagrees_with_the_mapping_is_refused(self):
        producer = FakeProducer()
        try:
            with self.assertRaises(ValueError) as refused:
                bulk['Ring'](producer.name, dict(MAPPING, bulk={'buffers': 8, 'max_bytes': 4096}))  # a page beyond the ring: macOS rounds to one
            self.assertIn('buffers', str(refused.exception))
        finally:
            producer.close()


class FullRingPolicy(unittest.TestCase):
    """The producer's policy for a full ring (#215), on the Python model of
    the native's bookkeeping (the count itself lives in workers/bridge/native.cc,
    which the native case proves): a ring of one buffer and a consumer that
    releases once, then never again."""
    def test_a_best_effort_ring_drops_the_newest_sample_and_counts_it(self):
        producer = FakeProducer(buffers=1)
        try:
            first = producer.write(0, [1.0]*360, [])
            for _ in range(5):
                self.assertIsNone(producer.write(0, [2.0]*360, []))
            # The startup window: dropped and counted, but not a run of full rings.
            self.assertEqual((producer.dropped, producer.full, len(producer.leases)), (5, 0, 1))
            self.assertEqual(producer.memory[:4], array.array('f', [1.0]).tobytes())  # the leased buffer is untouched
            producer.release({'index': 0, 'lease': first['lease']})
            self.assertIsNotNone(producer.write(0, [3.0]*360, []))
            for _ in range(3):
                self.assertIsNone(producer.write(0, [2.0]*360, []))
            self.assertEqual((producer.dropped, producer.full), (8, 3))  # counted, never a fault
        finally:
            producer.close()

    def test_a_reliable_ring_faults_after_the_declared_consecutive_full_rings_once_released_with_the_documented_message(self):
        producer = FakeProducer(buffers=1, reliability='reliable', fault_after=3)
        try:
            first = producer.write(0, [1.0]*360, [])
            for _ in range(4):
                producer.write(0, [2.0]*360, [])  # the startup window: more than fault_after, no fault
            producer.release({'index': 0, 'lease': first['lease']})
            producer.write(0, [3.0]*360, [])
            producer.write(0, [2.0]*360, [])
            producer.write(0, [2.0]*360, [])
            with self.assertRaises(RuntimeError) as faulted:
                producer.write(0, [2.0]*360, [])
            message = str(faulted.exception)
            self.assertEqual(message, 'reliable bulk ring saturated: scan after 3 consecutive full rings; evidence /tmp/bridge')
            self.assertEqual((producer.dropped, producer.full), (7, 3))
            # The count itself is C++ (no Python code to call): the native forms the same message, and the document quotes it.
            self.assertIn('"reliable bulk ring saturated: "', (root/'workers/bridge/native.cc').read_text())
            self.assertIn('`reliable bulk ring saturated: {mapping} after {n} consecutive full rings; evidence {path}`', (root/'docs/development/bridge.md').read_text())
        finally:
            producer.close()

    def test_a_release_ends_the_run_of_full_rings(self):
        producer = FakeProducer(buffers=1, reliability='reliable', fault_after=2)
        try:
            sample = producer.write(0, [1.0]*360, [])
            producer.release({'index': 0, 'lease': sample['lease']})
            sample = producer.write(0, [1.0]*360, [])
            producer.write(0, [2.0]*360, [])
            producer.release({'index': 0, 'lease': sample['lease']})
            self.assertIsNotNone(producer.write(0, [3.0]*360, []))
            self.assertEqual((producer.dropped, producer.full), (1, 0))
        finally:
            producer.close()


if __name__ == '__main__':
    unittest.main()
