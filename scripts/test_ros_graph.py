#!/usr/bin/env python3
"""The observer's discovery report (#168): subscriber QoS, the compatibility verdict per publisher and subscriber pair, service clients and actions."""
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace as NS

workers=Path(__file__).resolve().parents[1]/'workers'
helper=runpy.run_path(str(workers/'ros_graph.py'))
verdict, graph=helper['verdict'], helper['graph']

def endpoint(node, reliability, durability):
    return NS(node_name=node, node_namespace='/', topic_type='sensor_msgs/msg/LaserScan',
              topic_type_hash='RIHS01_ab', endpoint_gid=[1, 2],
              qos_profile=NS(reliability=NS(name=reliability), durability=NS(name=durability)))

class FakeNode:
    def get_node_names_and_namespaces(self): return [('fsm_demo_node','/'), ('ros_gz_bridge','/')]
    def get_topic_names_and_types(self): return [('/scan',['sensor_msgs/msg/LaserScan'])]
    def get_publishers_info_by_topic(self, topic):
        return [endpoint('ros_gz_bridge','BEST_EFFORT','VOLATILE')]
    def get_subscriptions_info_by_topic(self, topic):
        return [endpoint('fsm_demo_node','RELIABLE','VOLATILE'), endpoint('rviz','BEST_EFFORT','VOLATILE')]
    def get_service_names_and_types_by_node(self, name, namespace):
        if name=='ros_gz_bridge': raise RuntimeError('node left')
        return [('/fsm_demo_node/get_parameters',['rcl_interfaces/srv/GetParameters'])]
    def get_client_names_and_types_by_node(self, name, namespace):
        return {'fsm_demo_node':[('/map_server/load_map',['nav2_msgs/srv/LoadMap']),
                                 ('/navigate/_action/send_goal',['nav2_msgs/action/NavigateToPose_SendGoal'])]}.get(name,[])

def action_servers(name, namespace):
    return {'ros_gz_bridge':[('/dock',['robot_msgs/action/Dock'])]}.get(name,[])

def action_clients(name, namespace):
    if name=='ros_gz_bridge': raise RuntimeError('node left')
    return [('/navigate',['nav2_msgs/action/NavigateToPose'])]

class Verdict(unittest.TestCase):
    def test_only_two_combinations_are_incompatible(self):
        self.assertEqual(verdict({'reliability':'BEST_EFFORT','durability':'VOLATILE'},
                                 {'reliability':'RELIABLE','durability':'VOLATILE'}), 'incompatible')
        self.assertEqual(verdict({'reliability':'RELIABLE','durability':'VOLATILE'},
                                 {'reliability':'RELIABLE','durability':'TRANSIENT_LOCAL'}), 'incompatible')
        for pub_r in ('RELIABLE','BEST_EFFORT','SYSTEM_DEFAULT'):
            for pub_d in ('VOLATILE','TRANSIENT_LOCAL','SYSTEM_DEFAULT'):
                for sub_r in ('RELIABLE','BEST_EFFORT','SYSTEM_DEFAULT'):
                    for sub_d in ('VOLATILE','TRANSIENT_LOCAL','SYSTEM_DEFAULT'):
                        bad=(pub_r=='BEST_EFFORT' and sub_r=='RELIABLE') or (pub_d=='VOLATILE' and sub_d=='TRANSIENT_LOCAL')
                        got=verdict({'reliability':pub_r,'durability':pub_d},{'reliability':sub_r,'durability':sub_d})
                        self.assertEqual(got, 'incompatible' if bad else 'compatible', (pub_r,pub_d,sub_r,sub_d))

class Discovery(unittest.TestCase):
    def setUp(self):
        self.report=graph(FakeNode(), action_servers, action_clients)

    def test_subscribers_carry_qos_and_each_pair_has_a_verdict(self):
        scan=self.report['topics'][0]
        self.assertEqual([s['qos'] for s in scan['subscribers']],
                         [{'reliability':'RELIABLE','durability':'VOLATILE'},
                          {'reliability':'BEST_EFFORT','durability':'VOLATILE'}])
        self.assertEqual(scan['pairs'], [{'publisher':0,'subscriber':0,'verdict':'incompatible'},
                                         {'publisher':0,'subscriber':1,'verdict':'compatible'}])

    def test_nodes_carry_service_clients_and_actions(self):
        demo, bridge=self.report['nodes']
        self.assertEqual(demo, {'name':'fsm_demo_node','namespace':'/','ownership':'external_or_unknown',
            # An action's hidden services are the action, not service clients.
            'service_clients':[{'name':'/map_server/load_map','types':['nav2_msgs/srv/LoadMap']}],
            'action_servers':[],
            'action_clients':[{'name':'/navigate','types':['nav2_msgs/action/NavigateToPose']}]})
        # A node that leaves between the discovery reads has none.
        self.assertEqual(bridge['action_servers'], [{'name':'/dock','types':['robot_msgs/action/Dock']}])
        self.assertEqual(bridge['action_clients'], [])
        self.assertEqual(self.report['services'], [{'name':'/fsm_demo_node/get_parameters',
            'types':['rcl_interfaces/srv/GetParameters'],'node':'fsm_demo_node','namespace':'/'}])

if __name__=='__main__':unittest.main()
