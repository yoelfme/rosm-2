"""The observer's discovery report (#151, #168), without rclpy so it is tested alone.

The action lookups are passed in: rclpy.action.graph reads the node's C handle.
"""


def verdict(publisher, subscriber):
    """A best-effort publisher with a reliable subscriber, or a volatile publisher
    with a transient-local subscriber, does not match. All else does."""
    if publisher['reliability'] == 'BEST_EFFORT' and subscriber['reliability'] == 'RELIABLE':
        return 'incompatible'
    if publisher['durability'] == 'VOLATILE' and subscriber['durability'] == 'TRANSIENT_LOCAL':
        return 'incompatible'
    return 'compatible'


def _by_node(lookup, name, namespace):
    # A node that leaves between the discovery reads has none.
    try:
        return lookup(name, namespace)
    except Exception:
        return []


def _named(pairs):
    return [{'name': name, 'types': types} for name, types in pairs]


def _qos(endpoint):
    return {'reliability': endpoint.qos_profile.reliability.name,
            'durability': endpoint.qos_profile.durability.name}


def _topic(node, name, types):
    publishers = node.get_publishers_info_by_topic(name)
    subscribers = node.get_subscriptions_info_by_topic(name)
    return {'name': name, 'types': types,
            'publishers': [{'node': p.node_name, 'namespace': p.node_namespace, 'type': p.topic_type,
                            'type_hash': str(p.topic_type_hash), 'gid': list(p.endpoint_gid),
                            'qos': _qos(p), 'ownership': 'external_or_unknown'} for p in publishers],
            'subscribers': [{'node': s.node_name, 'namespace': s.node_namespace, 'qos': _qos(s)}
                            for s in subscribers],
            # Indices into publishers and subscribers.
            'pairs': [{'publisher': i, 'subscriber': j, 'verdict': verdict(_qos(p), _qos(s))}
                      for i, p in enumerate(publishers) for j, s in enumerate(subscribers)]}


def graph(node, action_servers, action_clients):
    nodes = node.get_node_names_and_namespaces()
    return {'nodes': [{'name': n, 'namespace': ns, 'ownership': 'external_or_unknown',
                       'service_clients': _named(
                           (s, t) for s, t in _by_node(node.get_client_names_and_types_by_node, n, ns)
                           if '/_action/' not in s),
                       'action_servers': _named(_by_node(action_servers, n, ns)),
                       'action_clients': _named(_by_node(action_clients, n, ns))}
                      for n, ns in nodes],
            'topics': [_topic(node, n, types) for n, types in node.get_topic_names_and_types()],
            # Each service with the node that provides it (#151).
            'services': [{'name': s, 'types': types, 'node': n, 'namespace': ns}
                         for n, ns in nodes
                         for s, types in _by_node(node.get_service_names_and_types_by_node, n, ns)]}
