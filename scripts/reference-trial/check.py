#!/usr/bin/env python3
"""Independent analytic checker: validates capture inputs; never sets a fidelity margin."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def need(condition, reason):
    if not condition: raise ValueError(reason)
def read(path): return json.loads(path.read_text())
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def artifact(root, record):
    path=root/record['path']
    need(not Path(record['path']).is_absolute() and '..' not in Path(record['path']).parts, 'unsafe artifact path')
    need(path.resolve().is_relative_to(root.resolve()) and path.is_file(), 'missing or escaped artifact '+record['path'])
    need(path.stat().st_size==record['bytes'] and sha(path)==record['sha256'], 'hash changed: '+record['path'])
    return path

def integrity(root):
    index=read(root/'index.json')
    need(index['schema_version']==1 and len(index['manifests'])==1,'unsupported or ambiguous index')
    manifest=read(artifact(root,index['manifests'][0]))
    need(manifest['schema_version']==1,'unsupported manifest schema')
    seen=set()
    for entry in manifest['artifacts']:
        need(entry['path'] not in seen,'duplicate artifact'); seen.add(entry['path']); artifact(root,entry)
    required={'raw.jsonl','world.sdf','oracle.json','profile.json','effective.json','capture-request.json',
              'container-result.json','loaded-libraries.json','packages.lock.tsv','container-exits.json',
              'source/check.py','source/observer.cc','comparison.json','commands.json','environment.json','processes.json'}
    need(required<=seen,'required capture artifact unindexed')
    need(manifest['analysis']['sha256']==sha(root/'source/check.py'),'analyzer identity changed')
    need(manifest['reference']['value']['profile_sha256']==sha(root/'profile.json'),'profile identity changed')
    need(manifest['reference']['value']['lock_sha256']==sha(root/'packages.lock.tsv'),'lock identity changed')
    return manifest

def analyze_capture(root, oracle_path=None):
    request=read(root/'capture-request.json')
    result=read(root/'container-result.json')
    need(result['status']=='completed','trial '+result['status']+': '+result['reason'])
    need(not request['abort_after_steps'],'aborted trial cannot compare')
    need(all(e['status']==0 for e in read(root/'container-exits.json')),'failed process')
    oracle=read(oracle_path or root/'oracle.json')
    # Independently authored accepted physical inputs, not a fitted model of observations.
    expected={'schema_version':1,'length_unit':'m','time_unit':'s','frame':'world','initial_center_z_m':2,
              'initial_velocity_z_m_s':0,'gravity_z_m_s2':-9.8,'cube_half_height_m':0.2,'ground_surface_z_m':0}
    need(all(oracle.get(k)==v for k,v in expected.items()),'oracle inputs disagree with accepted freefall construction')
    world=ET.parse(root/'world.sdf').getroot().find('world')
    need(world is not None,'missing world')
    def numbers(path):
        node=world.find(path); need(node is not None,'missing SDF '+path); return [float(x) for x in node.text.split()]
    need(numbers('gravity')==[0,0,-9.8],'gravity input mismatch')
    need(numbers("model[@name='freefall_cube']/pose")==[0,0,2,0,0,0],'initial pose mismatch')
    body="model[@name='freefall_cube']/link"
    need(numbers(body+'/inertial/mass')==[1],'mass mismatch')
    need(numbers(body+'/collision/geometry/box/size')==[0.4]*3,'cube geometry mismatch')
    for axis in ['ixx','iyy','izz']:
        need(math.isclose(numbers(body+'/inertial/inertia/'+axis)[0],2/75,rel_tol=0,abs_tol=1e-17),'analytic cube inertia mismatch')
    for axis in ['ixy','ixz','iyz']: need(numbers(body+'/inertial/inertia/'+axis)==[0],'off-diagonal inertia mismatch')
    need(numbers("model[@name='ground']/pose")==[0]*6,'ground pose mismatch')
    need(numbers("model[@name='ground']/link/collision/geometry/plane/normal")==[0,0,1],'ground normal mismatch')
    need(numbers("model[@name='ground']/link/collision/geometry/plane/size")==[20,20],'ground size mismatch')
    need(numbers('physics/max_step_size')==[0.001],'step mismatch')
    need(world.findtext('physics/dart/solver/solver_type')=='dantzig','solver mismatch')
    need(world.findtext('physics/dart/collision_detector')=='bullet','collision detector mismatch')
    for collision in world.findall('model/link/collision'):
        for key, value in [('mu',0.8),('mu2',0.8),('slip1',0),('slip2',0)]:
            need(float(collision.findtext('surface/friction/ode/'+key))==value,'contact material mismatch')
        need(collision.findtext('surface/bounce/restitution_coefficient')=='0','restitution mismatch')
    effective=read(root/'effective.json')
    for key,value in {'physics_engine':'gz-physics-dartsim-plugin','max_step_size_s':0.001,'real_time_factor':1,
                      'solver':'dantzig','collision_detector':'bullet','max_contacts':20,'gravity_world_m_s2':[0,0,-9.8],'mass_kg':1}.items():
        need(effective.get(key)==value,'effective '+key+' mismatch')
    need(effective.get('contact_constraint')=={'error_allowance_m':0.0,'error_reduction_parameter':0.01,
         'max_error_reduction_velocity_m_s':0.001,'constraint_force_mixing':0.00001},'unfrozen DART contact solver defaults')
    engine_log=(root/'engine.log').read_text()
    need('DantzigBoxedLcpSolver' in engine_log and 'bullet' in engine_log,'effective backend solver selection unconfirmed')
    need('Options will be ignored' not in engine_log and 'max contacts feature is only supported' not in engine_log,'engine ignored declared settings')
    libraries=read(root/'loaded-libraries.json')
    need(any('gz-physics7-dartsim-plugin.so.7.8.0' in path for path in libraries),'DART backend absent from loaded process maps')
    rows=[json.loads(line) for line in (root/'raw.jsonl').read_text().splitlines()]
    need(len(rows)==1200,'missing samples: expected 1200 physics observations')
    for i,row in enumerate(rows,1):
        need(row['schema_version']==1 and row['iteration']==i and row['sim_ns']==i*1000000 and row['dt_ns']==1000000,'missing, duplicate or misaligned sample identity')
        need(all(row.get(k)==v for k,v in {'frame':'world','length_unit':'m','time_unit':'ns','velocity_unit':'m/s','contact_depth_unit':'m','contact_force_unit':'N'}.items()),'inconsistent units or frames')
        need(row['entity']==effective['link_entity'],'measurement entity changed')
        need(all(isinstance(v,(int,float)) and math.isfinite(v) for key in ['position','linear_velocity','quaternion_wxyz'] for v in row[key]),'nonfinite or missing measurement')
        need(len(row['position'])==3 and len(row['linear_velocity'])==3 and len(row['quaternion_wxyz'])==4,'invalid measurement dimensions')
        need(isinstance(row['contacts'],list),'missing contact observation')
        if i>1: need(row['wall_monotonic_ns']>rows[i-2]['wall_monotonic_ns'],'nonmonotonic reference wall clock')
    contact=[row for row in rows if row['contacts']]
    need(contact,'no ground contact observations')
    # Continuous Newtonian equations, without engine timestep correction or data fitting.
    z0=oracle['initial_center_z_m']; v0=oracle['initial_velocity_z_m_s']; g=oracle['gravity_z_m_s2']
    contact_time=math.sqrt(2*(z0-oracle['ground_surface_z_m']-oracle['cube_half_height_m'])/-g)
    first_contact=contact[0]['sim_ns']/1e9
    precontact=[r for r in rows if r['sim_ns']/1e9<min(first_contact,contact_time)]
    need(precontact,'no precontact samples')
    zerrors=[]; verrors=[]
    for row in precontact:
        t=row['sim_ns']/1e9
        zerrors.append(row['position'][2]-(z0+v0*t+0.5*g*t*t))
        verrors.append(row['linear_velocity'][2]-(v0+g*t))
    span_ns=rows[-1]['sim_ns']-rows[0]['sim_ns']
    return {'schema_version':1,'comparison':'valid_descriptive_only','gate_result':'blocked',
            'reason':'Exact construction and capture completeness checked; engineering limits, reference calibration, margins and independent approvals remain pending',
            'samples':len(rows),'precontact_samples':len(precontact),'independent_trials':1,
            'construction':'pass','effective':effective,
            'sampling':{'physics_observation_hz':(len(rows)-1)*1e9/span_ns,'native_contact_report_observation_hz':(len(rows)-1)*1e9/span_ns,
                        'contacts_present_steps':len(contact),'contact_ros_output':'not applicable: no ROS adapter in this independent trial',
                        'sampling':'every physics step; no decimation, no interpolation', 'settling_sim_s':0,'measurement_sim_s':[0.001,1.2]},
            'oracle':{'z_at_0_5_s_m':round(z0+v0*0.5+0.5*g*0.5**2,15),'geometric_contact_time_s':contact_time,
                      'first_observed_contact_s':first_contact,'alignment':'absolute simulation time; no fitted shift'},
            'deviation':{'max_abs_z_error_m':max(map(abs,zerrors)),'rms_z_error_m':math.sqrt(sum(e*e for e in zerrors)/len(zerrors)),
                         'max_abs_vz_error_m_s':max(map(abs,verrors)),'last_center_z_m':rows[-1]['position'][2],
                         'max_reported_contact_depth_m':max(p['depth'] for r in contact for c in r['contacts'] for p in c['points'] if p['depth'] is not None)},
            'limits':['No native candidate compared','No calibrated numerical tolerance or uncertainty','No G4 pass',
                      'Contact force/normal retain backend raw orientation; signed collision force, torque and solver impulse unavailable',
                      'Nominal 20x20 SDF plane is realized by pinned DART as a 2100m box with top at z=0; this isolated cube uses only the central surface',
                      'One deterministic trial is not an independent noise sample set; not the required calibration pilot',
                      'No rendering, ROS clock/TF adapter, full S2 mechanism, LAN or native performance qualification']}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('trial',type=Path)
    parser.add_argument('--oracle',type=Path,help='explicit independent oracle input; must agree with frozen accepted construction')
    args=parser.parse_args()
    try:
        integrity(args.trial)
        report=analyze_capture(args.trial,args.oracle)
        report['integrity']='valid'
        print(json.dumps(report,indent=2,allow_nan=False)); return 0
    except (ValueError,KeyError,TypeError,OSError,ET.ParseError) as error:
        print(json.dumps({'comparison':'invalid','gate_result':'blocked','reason':str(error)})); return 1

if __name__=='__main__': sys.exit(main())
