"""Generate and freeze both primitive-only simulator fixtures before any run."""
from pathlib import Path
import json
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
TEMPLATE = '''<?xml version="1.0"?>
<sdf version="1.9">
  <world name="native_probe">
    <gravity>0 0 -9.8</gravity>
    <physics name="probe_physics" type="ignored">
      <max_step_size>0.001</max_step_size><real_time_factor>1.0</real_time_factor>
    </physics>
    <plugin filename="gz-sim-physics-system" name="gz::sim::systems::Physics"/>
    <plugin filename="gz-sim-scene-broadcaster-system" name="gz::sim::systems::SceneBroadcaster"/>
    <plugin filename="gz-sim-contact-system" name="gz::sim::systems::Contact"/>
    <plugin filename="gz-sim-imu-system" name="gz::sim::systems::Imu"/>
    <plugin filename="gz-sim-sensors-system" name="gz::sim::systems::Sensors">
      <render_engine>ogre2</render_engine><render_engine_api_backend>metal</render_engine_api_backend>
    </plugin>
    <scene><ambient>0.8 0.8 0.8 1</ambient><background>0.05 0.05 0.05 1</background><shadows>false</shadows></scene>
    <light name="sun" type="directional">
      <pose>0 0 10 0 0 0</pose><diffuse>0.8 0.8 0.8 1</diffuse><specular>0 0 0 1</specular>
      <direction>1 0 -1</direction><cast_shadows>false</cast_shadows>
    </light>
    <model name="ground"><static>true</static><link name="link">
      <collision name="ground_collision"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry></collision>
      <visual name="visual"><geometry><plane><normal>0 0 1</normal><size>20 20</size></plane></geometry></visual>
    </link></model>
    <model name="falling"><pose>-2 2 2 0 0 0</pose><link name="body">
      <inertial><mass>1</mass><inertia><ixx>0.0266667</ixx><iyy>0.0266667</iyy><izz>0.0266667</izz></inertia></inertial>
      <collision name="fall_collision"><geometry><box><size>0.4 0.4 0.4</size></box></geometry></collision>
      <visual name="visual"><geometry><box><size>0.4 0.4 0.4</size></box></geometry></visual>
      <sensor name="contact" type="contact"><always_on>true</always_on><update_rate>100</update_rate>
        <topic>/probe/contact</topic><contact><collision>fall_collision</collision><topic>/probe/contact</topic></contact>
      </sensor>
      <sensor name="imu" type="imu"><always_on>true</always_on><update_rate>100</update_rate><topic>/probe/imu</topic><imu/></sensor>
    </link></model>
    <model name="pendulum"><pose>-2 -2 2 0 0.6 0</pose>
      <link name="rod"><pose>0 0 -0.5 0 0 0</pose>
        <inertial><mass>1</mass><inertia><ixx>0.0841667</ixx><iyy>0.0841667</iyy><izz>0.00166667</izz></inertia></inertial>
        <collision name="collision"><geometry><box><size>0.1 0.1 1</size></box></geometry></collision>
        <visual name="visual"><geometry><box><size>0.1 0.1 1</size></box></geometry></visual>
      </link>
      <joint name="hinge" type="revolute"><pose relative_to="__model__">0 0 0 0 0 0</pose>
        <parent>world</parent><child>rod</child><axis><xyz>0 1 0</xyz><dynamics><damping>0.01</damping></dynamics></axis>
      </joint>
      <plugin filename="gz-sim-joint-state-publisher-system" name="gz::sim::systems::JointStatePublisher"><topic>/probe/joint</topic><joint_name>hinge</joint_name></plugin>
    </model>
    <model name="target"><static>true</static><pose>@DISTANCE@ 0 1 0 0 0</pose><link name="link">
      <collision name="collision"><geometry><box><size>0.5 2 2</size></box></geometry></collision>
      <visual name="visual"><geometry><box><size>0.5 2 2</size></box></geometry>
        <material><ambient>@COLOR@</ambient><diffuse>@COLOR@</diffuse><emissive>@COLOR@</emissive><specular>0 0 0 1</specular></material>
      </visual>
    </link></model>
    <model name="rig"><static>true</static><pose>0 0 1 0 0 0</pose><link name="sensor_link">
      <sensor name="lidar" type="gpu_lidar"><always_on>true</always_on><update_rate>10</update_rate><topic>/probe/scan</topic>
        <lidar><scan><horizontal><samples>65</samples><resolution>1</resolution><min_angle>-0.4</min_angle><max_angle>0.4</max_angle></horizontal></scan>
          <range><min>0.05</min><max>10</max><resolution>0.001</resolution></range>
        </lidar>
      </sensor>
      <sensor name="rgb" type="camera"><always_on>true</always_on><update_rate>10</update_rate><topic>/probe/rgb</topic>
        <camera><horizontal_fov>1.0</horizontal_fov><image><width>96</width><height>64</height><format>R8G8B8</format></image><clip><near>0.05</near><far>10</far></clip></camera>
      </sensor>
      <sensor name="depth" type="depth_camera"><always_on>true</always_on><update_rate>10</update_rate><topic>/probe/depth</topic>
        <camera><horizontal_fov>1.0</horizontal_fov><image><width>96</width><height>64</height><format>R_FLOAT32</format></image><clip><near>0.05</near><far>10</far></clip></camera>
      </sensor>
    </link></model>
  </world>
</sdf>
'''

def main():
    fixtures = HERE / 'fixtures'
    fixtures.mkdir(exist_ok=True)
    for name, distance, color in [('near-red', 3, '1 0 0 1'), ('far-blue', 4, '0 0 1 1')]:
        (fixtures / f'{name}.sdf').write_text(TEMPLATE.replace('@DISTANCE@', str(distance)).replace('@COLOR@', color))
    physics = ET.fromstring(TEMPLATE.replace('@DISTANCE@', '3').replace('@COLOR@', '1 0 0 1'))
    world = physics.find('world')
    for element in list(world):
        if element.get('name') in ('gz::sim::systems::Sensors', 'rig'):
            world.remove(element)
    ET.indent(physics)
    (fixtures / 'physics-only.sdf').write_text(ET.tostring(physics, encoding='unicode')+'\n')
    expectations = {
        'scope': 'Bounded feasibility observations, not release fidelity/performance gates',
        'physics_step_s': 0.001, 'server_iterations': 8000, 'server_wall_watchdog_s': 40,
        'repetitions': 2, 'minimum_sensor_samples': 10,
        'image_width': 96, 'image_height': 64, 'lidar_samples': 65,
        'distance_tolerance_m': 0.08, 'color_channel_margin': 30,
        'target_center_x_m': {'near-red': 3.0, 'far-blue': 4.0},
        'target_front_distance_m': {'near-red': 2.75, 'far-blue': 3.75},
        'fall_initial_z_m': 2.0, 'fall_rest_z_m': 0.2, 'fall_rest_tolerance_m': 0.04,
        'observed_drop_min_m': 0.5, 'joint_position_span_min_rad': 0.2,
        'imu_freefall_max_abs_accel_m_s2': 1.0, 'imu_freefall_window_s': [0.1, 0.4],
        'imu_settled_accel_z_m_s2': 9.8, 'imu_settled_tolerance_m_s2': 0.5,
        'imu_settled_after_s': 2.0, 'cadence_expected_sim_hz': {'scan': 10, 'rgb': 10, 'depth': 10, 'imu': 100},
        'timestamp_rule': 'Finite, nondecreasing, and at least two distinct simulation timestamps per stream',
        'render_engine': 'ogre2', 'render_backend': 'metal', 'physics_engine': 'DART default',
        'noise': 'No sensor noise configured for geometric feasibility checks',
        'coordinates': 'World Z up, gravity -Z, sensor forward +X; image center and central horizontal ray face target front',
    }
    (HERE / 'expectations.json').write_text(json.dumps(expectations, indent=2)+'\n')

if __name__ == '__main__':
    main()
