// Native boundary only: observe original messages and make exactly one request
// per line: a world control, a spawn (mode 3) whose EntityFactory follows the
// three numbers as protobuf JSON (#200), or a remove (mode 4) whose Entity
// follows them the same way (#202).
// Control policy, identities and process ownership remain outside Gazebo.
#include <gz/transport/Node.hh>
#include <gz/transport/config.hh>
#include <gz/msgs/config.hh>
#include <gz/msgs/clock.pb.h>
#include <gz/msgs/world_stats.pb.h>
#include <gz/msgs/world_control.pb.h>
#include <gz/msgs/entity_factory.pb.h>
#include <gz/msgs/entity.pb.h>
#include <gz/msgs/boolean.pb.h>
#include <gz/msgs/pose_v.pb.h>
#include <google/protobuf/util/json_util.h>
#include <chrono>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>

namespace {
std::mutex output;
const auto start = std::chrono::steady_clock::now();
uint64_t ns() {
  return std::chrono::duration_cast<std::chrono::nanoseconds>(
      std::chrono::steady_clock::now() - start).count();
}
void emit(const char *kind, const google::protobuf::Message &msg) {
  std::string json;
  if (!google::protobuf::util::MessageToJsonString(msg, &json).ok()) {
    std::cerr << "native protobuf JSON serialization failed\n";
    std::exit(3);
  }
  std::lock_guard<std::mutex> lock(output);
  std::cout << "{\"kind\":\"" << kind << "\",\"native_observed_ns\":" << ns()
            << ",\"message\":" << json << "}\n" << std::flush;
}
void clockSample(const gz::msgs::Clock &msg) { emit("clock", msg); }
void poseSample(const gz::msgs::Pose_V &msg) { emit("pose", msg); }
void statsSample(const gz::msgs::WorldStatistics &msg) { emit("stats", msg); }
}
int main(int argc, char **argv) {
  if (argc < 2 || argc > 4) { std::cerr << "usage: harmonic-native WORLD [CONTROL_SERVICE [RESET_SERVICE]]\n"; return 2; }
  const std::string world = argv[1];
  const std::string service = argc >= 3 ? argv[2] : "/world/" + world + "/control";
  const std::string resetService = argc == 4 ? argv[3] : service;
  const std::string createService = "/world/" + world + "/create";
  const std::string removeService = "/world/" + world + "/remove";
  gz::transport::Node node;
  gz::transport::SubscribeOptions options;
  options.SetMsgsPerSec(50);
  if (!node.Subscribe("/world/" + world + "/clock", clockSample, options) ||
      !node.Subscribe("/world/" + world + "/stats", statsSample, options)) {
    std::cerr << "native subscribe registration failed\n"; return 3;
  }
  node.Subscribe("/world/" + world + "/pose/info", poseSample, options);
  {
    std::lock_guard<std::mutex> lock(output);
    std::cout << "{\"kind\":\"ready\",\"transport\":\"" << GZ_TRANSPORT_VERSION_FULL
              << "\",\"msgs\":\"" << GZ_MSGS_VERSION_FULL << "\"}\n" << std::flush;
  }
  std::string line;
  while (std::getline(std::cin, line)) {
    if (line.size() > 4096) { std::cerr << "native request exceeds bound\n"; return 4; }
    std::istringstream input(line);
    uint64_t id = 0;
    unsigned timeout = 0;
    int pause = 0;
    std::string extra;
    if (!(input >> id >> pause >> timeout) || !id || (pause < 0 || pause > 4) ||
        !timeout || timeout > 60000) {
      std::cerr << "invalid native control request\n"; return 4;
    }
    gz::msgs::Boolean reply;
    bool result = false;
    bool executed = false;
    if (pause == 3) {
      std::getline(input, extra);
      gz::msgs::EntityFactory request;
      if (!google::protobuf::util::JsonStringToMessage(extra, &request).ok()) {
        std::cerr << "invalid native spawn request\n"; return 4;
      }
      executed = node.Request(createService, request, timeout, reply, result);
    } else if (pause == 4) {
      std::getline(input, extra);
      gz::msgs::Entity request;
      if (!google::protobuf::util::JsonStringToMessage(extra, &request).ok()) {
        std::cerr << "invalid native remove request\n"; return 4;
      }
      executed = node.Request(removeService, request, timeout, reply, result);
    } else {
      if (input >> extra) { std::cerr << "invalid native control request\n"; return 4; }
      gz::msgs::WorldControl request;
      request.set_pause(pause != 0);
      if (pause == 2) request.mutable_reset()->set_all(true);
      executed = node.Request(pause == 2 ? resetService : service, request,
                              timeout, reply, result);
    }
    std::string original;
    if (!google::protobuf::util::MessageToJsonString(reply, &original).ok()) return 3;
    std::lock_guard<std::mutex> lock(output);
    std::cout << "{\"kind\":\"control\",\"request_id\":\"" << id
              << "\",\"native_observed_ns\":" << ns()
              << ",\"executed\":" << (executed ? "true" : "false")
              << ",\"result\":" << (result ? "true" : "false")
              << ",\"data\":" << (reply.data() ? "true" : "false")
              << ",\"original_response\":" << original << "}\n" << std::flush;
  }
}
