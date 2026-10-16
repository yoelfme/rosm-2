// Inject a real Gazebo Transport service rejection. Never impersonate world state.
#include <gz/transport/Node.hh>
#include <gz/msgs/world_control.pb.h>
#include <gz/msgs/boolean.pb.h>
#include <chrono>
#include <iostream>
#include <thread>
bool reject(const gz::msgs::WorldControl &request, gz::msgs::Boolean &response) {
  response.set_data(false);
  std::cerr << "injected native rejection; request: " << request.DebugString()
            << "response: " << response.DebugString() << "callback_result: false\n" << std::flush;
  return false;
}
int main() {
  gz::transport::Node node;
  if (!node.Advertise("/rosm_test/reject", reject)) return 2;
  std::cout << "READY\n" << std::flush;
  std::this_thread::sleep_for(std::chrono::seconds(30));
}
