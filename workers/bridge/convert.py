"""Field conversions of the typed bridge (#209, #211): an exchange packet becomes a
plain dict in the ROS message's shape, which ros.py applies with
rosidl_runtime_py.set_message_fields. No rclpy here, so a recorded Gazebo
sample is checked field by field by scripts/test_bridge_convert.py."""
import array


def stamp(stamp_ns):
    sec, nanosec = divmod(stamp_ns, 1_000_000_000)
    return {'sec': sec, 'nanosec': nanosec}


def frame(mapping, packet):
    """The declared frame wins; an absent frame_id copies the Gazebo header's (#322)."""
    return mapping.get('frame_id') or packet['data']['frame']


def xyz(values):
    return dict(zip('xyz', map(float, values)))


def xyzw(values):
    return dict(zip('xyzw', map(float, values)))


def odometry(mapping, packet):
    """nav_msgs/Odometry: the mapping's frames, the sample's pose and twist.
    Both covariances stay zero: gz.msgs.Odometry carries none, and zero
    means unknown in ROS. No child_frame_id leaves the field empty."""
    data = packet['data']
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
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
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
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
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
            'height': d['shape'][0], 'width': d['shape'][1], 'encoding': d['encoding'], 'is_bigendian': 0,
            'step': d['stride'], 'data': data}


def camera_info(mapping, packet):
    """sensor_msgs/CameraInfo (#322): the size, the distortion model and its
    coefficients, and the K, R and P matrices as the camera wrote them."""
    d = packet['data']
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
            'width': d['width'], 'height': d['height'], 'distortion_model': d['distortion_model'],
            **{k: list(map(float, d[k])) for k in ('d', 'k', 'r', 'p')}}


def nav_sat_fix(mapping, packet):
    """sensor_msgs/NavSatFix from gz.msgs.NavSat (#322), as upstream ros_gz:
    a GPS fix (status 0, service 1); the covariance is zero with type 0,
    unknown, because gz.msgs.NavSat carries none."""
    d = packet['data']
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
            'status': {'status': 0, 'service': 1},
            **{k: float(d[k]) for k in ('latitude', 'longitude', 'altitude')},
            'position_covariance': [0.0] * 9, 'position_covariance_type': 0}


def point_cloud2(mapping, packet, payload):
    """sensor_msgs/PointCloud2 from a leased bulk buffer (#322): the
    descriptor's [height, width], fields, point step (stride) and row step,
    the bytes as the sensor wrote them."""
    d = packet['data']
    data = array.array('B')
    data.frombytes(payload)
    return {'header': {'stamp': stamp(packet['stamp_ns']), 'frame_id': frame(mapping, packet)},
            'height': d['shape'][0], 'width': d['shape'][1], 'fields': [dict(f) for f in d['fields']],
            'is_bigendian': d['is_bigendian'], 'point_step': d['stride'], 'row_step': d['row_step'],
            'data': data, 'is_dense': d['is_dense']}
