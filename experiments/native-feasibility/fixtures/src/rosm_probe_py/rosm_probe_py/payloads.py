"""Frozen capability-probe payloads; not a product API or performance test."""
import json
import time

from rosm_probe_interfaces.msg import Packet, Sample


def emit(event, **details):
    print(json.dumps({'event': event, 'monotonic': time.monotonic(), **details},
                     sort_keys=True), flush=True)


def expected_packet(sequence):
    def sample(index):
        return {'frame': f'frame_{index}',
                'point': [float(index), -float(index), index + 0.5],
                'samples': [index, -index, index * 2], 'valid': index % 2 == 0}
    return {'sequence': sequence, 'sample': sample(sequence),
            'neighbors': [sample(sequence + 100), sample(sequence + 200)],
            'labels': ['native-jazzy', f'packet-{sequence}', 'robotica-\u00f1']}


def make_packet(sequence):
    values = expected_packet(sequence)
    return Packet(sequence=sequence, sample=Sample(**values['sample']),
                  neighbors=[Sample(**item) for item in values['neighbors']],
                  labels=values['labels'])


def packet_dict(packet):
    def sample(item):
        return {'frame': item.frame, 'point': list(item.point),
                'samples': list(item.samples), 'valid': item.valid}
    return {'sequence': packet.sequence, 'sample': sample(packet.sample),
            'neighbors': [sample(item) for item in packet.neighbors],
            'labels': list(packet.labels)}
