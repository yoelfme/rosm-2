"""Freeze bridge fixture and observation bounds without editing sensor fixtures."""
from pathlib import Path
import json
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
root = ET.parse(HERE.parent/'fixtures/near-red.sdf')
model = root.find('./world/model[@name="pendulum"]')
plugin = ET.SubElement(model,'plugin',filename='gz-sim-joint-controller-system',name='gz::sim::systems::JointController')
ET.SubElement(plugin,'joint_name').text = 'hinge'
ET.SubElement(plugin,'topic').text = '/probe/joint_cmd'
ET.SubElement(plugin,'initial_velocity').text = '0'
ET.SubElement(plugin,'use_force_commands').text = 'false'
ET.indent(root)
root.write(HERE/'bridge.sdf',encoding='unicode',xml_declaration=True)
(HERE/'expectations.json').write_text(json.dumps({
  'scope':'Disposable process adapter feasibility; no ros_gz API/package compatibility claim',
  'repeats':2,'server_iterations':8000,'server_wall_watchdog_s':40,'exercise_wall_watchdog_s':50,
  'command_phases':[{'begin':1.0,'end':3.0,'velocity':0.75},{'begin':3.0,'end':5.0,'velocity':-0.5},{'begin':5.0,'end':7.0,'velocity':0.0}],
  'velocity_windows':[{'begin':1.5,'end':2.8,'velocity':0.75},{'begin':3.5,'end':4.8,'velocity':-0.5},{'begin':5.5,'end':6.8,'velocity':0.0}],
  'velocity_tolerance_rad_s':0.08,'minimum_velocity_samples_per_window':20,
  'scan_samples_min':20,'scan_range_count':65,'scan_center_expected_m':2.75,'scan_tolerance_m':0.08,
  'clock_samples_min':100,'final_node_time_min_s':7.4,'clock_header_skew_max_s':0.15,
  'joint_motion_span_min_rad':0.5,'frame_mapping':'rig::sensor_link::lidar -> probe_lidar; no TF claim',
  'scan_time_mapping_s':0.1,'time_increment_s':0.0,'transport_clock_throttle_sim_hz':50,
  'process_boundary':'JSON pipes only; separate Pixi environments, no shared Python modules or dynamic library paths'
},indent=2)+'\n')
