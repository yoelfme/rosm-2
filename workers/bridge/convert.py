"""Field conversions of the typed bridge (#209, #211): an exchange packet becomes a
plain dict in the ROS message's shape, which ros.py applies with
rosidl_runtime_py.set_message_fields. No rclpy here, so a recorded Gazebo
sample is checked field by field by scripts/test_bridge_convert.py."""
import array


def stamp(stamp_ns):
    sec, nanosec = divmod(stamp_ns, 1_000_000_000)
    return {'sec': sec, 'nanosec': nanosec}


def xyz(values):
    return dict(zip('xyz', map(float, values)))


def xyzw(values):
    return dict(zip('xyzw', map(float, values)))


def odometry(mapping, packet):
    """nav_msgs/Odometry: the mapping's frames, the sample's pose and twist.
    Both covariances stay zero: gz.msgs.Odometry carries none, and zero
    means unknown in ROS. No child_frame_id leaves the field empty."""
    data = packet['data']
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': mapping['frame_id']},
            'child_frame_id': mapping.get('child_frame_id') or '',
            'pose': {'pose': {'position': xyz(data['position']), 'orientation': xyzw(data['orientation'])},
                     'covariance': [0.0] * 36},
            'twist': {'twist': {'linear': xyz(data['linear']), 'angular': xyz(data['angular'])},
                      'covariance': [0.0] * 36}}


def tf(mapping, packet):
    """tf2_msgs/TFMessage: one TransformStamped per Pose_V entry with the
    frames that entry's header carried (#210). The mapping declares no
    frame, so an entry with an empty frame is refused by index: no
    transform is invented."""
    transforms = []
    for index, entry in enumerate(packet['data']['transforms']):
        for field in ('frame_id', 'child_frame_id'):
            if not entry[field]:
                raise ValueError(f'tf entry {index} of mapping {mapping["id"]} has an empty {field}')
        transforms.append({'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': entry['frame_id']},
                           'child_frame_id': entry['child_frame_id'],
                           'transform': {'translation': xyz(entry['translation']), 'rotation': xyzw(entry['rotation'])}})
    return {'transforms': transforms}
def joint_state(mapping, packet):
    """sensor_msgs/JointState: the sample's joint names, positions and
    velocities in one order; no frame (the mapping declares none) and an
    empty effort, which the JointStatePublisher system does not write."""
    del mapping  # declares no frame
    data = packet['data']
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': ''},
            'name': list(data['name']), 'position': list(map(float, data['position'])),
            'velocity': list(map(float, data['velocity'])), 'effort': []}



def laser_scan(mapping, packet, payload):
    """sensor_msgs/LaserScan from a leased bulk buffer (#213): rows of float32,
    the ranges then the intensities when the descriptor's shape has two rows,
    taken as IEEE values so infinities survive; the mapping's frame and the
    descriptor's scalars (gz.msgs.LaserScan has no time_increment or
    scan_time, so the native writes 0 for both)."""
    d = packet['data']
    count = d['shape'][1]
    values = array.array('f')
    values.frombytes(payload)
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': mapping['frame_id']},
            **{k: float(d[k]) for k in ('angle_min', 'angle_max', 'angle_increment', 'time_increment', 'scan_time', 'range_min', 'range_max')},
            'ranges': values[:count], 'intensities': values[count:]}


def image(mapping, packet, payload):
    """sensor_msgs/Image from a leased bulk buffer (#214): the descriptor's
    [height, width] shape, its ROS encoding and row step, the bytes as the
    camera wrote them (little-endian host, so is_bigendian 0), the mapping's
    frame. The bytes go in as a byte array, never through JSON."""
    d = packet['data']
    data = array.array('B')
    data.frombytes(payload)
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': mapping['frame_id']},
            'height': d['shape'][0], 'width': d['shape'][1], 'encoding': d['encoding'], 'is_bigendian': 0,
            'step': d['stride'], 'data': data}
