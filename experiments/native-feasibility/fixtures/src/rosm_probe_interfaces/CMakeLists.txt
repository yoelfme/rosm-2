cmake_minimum_required(VERSION 3.16)
project(rosm_probe_interfaces)
find_package(ament_cmake REQUIRED)
find_package(rosidl_default_generators REQUIRED)
rosidl_generate_interfaces(${PROJECT_NAME}
  "msg/Sample.msg"
  "msg/Packet.msg"
  "srv/Correlate.srv"
  "action/Accumulate.action"
)
ament_export_dependencies(rosidl_default_runtime)
ament_package()
