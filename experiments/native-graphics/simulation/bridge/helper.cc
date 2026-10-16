#include <gz/transport/Node.hh>
#include <gz/msgs/clock.pb.h>
#include <gz/msgs/double.pb.h>
#include <gz/msgs/laserscan.pb.h>
#include <gz/msgs/model.pb.h>
#include <gz/msgs/server_control.pb.h>
#include <gz/msgs/boolean.pb.h>
#include <google/protobuf/util/json_util.h>

#include <cmath>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>

namespace {
std::mutex output;
double lastClock = -1;
double lastJoint = -1;
double seconds(const gz::msgs::Time &t) { return t.sec()+t.nsec()*1e-9; }
void number(std::ostream &out, double n) {
  if (std::isfinite(n)) out << n; else out << "null";
}
void scan(const gz::msgs::LaserScan &m) {
  std::lock_guard<std::mutex> lock(output);
  std::cout << "{\"kind\":\"scan\",\"sec\":" << m.header().stamp().sec()
            << ",\"nsec\":" << m.header().stamp().nsec()
            << ",\"angle_min\":" << m.angle_min() << ",\"angle_max\":" << m.angle_max()
            << ",\"angle_step\":" << m.angle_step() << ",\"range_min\":" << m.range_min()
            << ",\"range_max\":" << m.range_max() << ",\"ranges\":[";
  for (int i=0; i<m.ranges_size(); ++i) { if (i) std::cout << ','; number(std::cout,m.ranges(i)); }
  std::cout << "],\"intensities\":[";
  for (int i=0; i<m.intensities_size(); ++i) { if (i) std::cout << ','; number(std::cout,m.intensities(i)); }
  std::cout << "]}\n" << std::flush;
}
void clockMessage(const gz::msgs::Clock &m) {
  std::lock_guard<std::mutex> lock(output);
  double now = seconds(m.sim());
  if (now-lastClock < 0.019999) return;
  lastClock = now;
  std::cout << "{\"kind\":\"clock\",\"sec\":" << m.sim().sec()
            << ",\"nsec\":" << m.sim().nsec() << "}\n" << std::flush;
}
void joint(const gz::msgs::Model &m) {
  std::lock_guard<std::mutex> lock(output);
  double now = seconds(m.header().stamp());
  if (now-lastJoint < 0.019999) return;
  lastJoint = now;
  for (const auto &j : m.joint()) if (j.name()=="hinge") {
    std::cout << "{\"kind\":\"joint\",\"sec\":" << m.header().stamp().sec()
              << ",\"nsec\":" << m.header().stamp().nsec()
              << ",\"position\":" << j.axis1().position()
              << ",\"velocity\":" << j.axis1().velocity() << "}\n" << std::flush;
  }
}
}
int main() {
  std::cout << std::setprecision(12);
  gz::transport::Node node;
  auto command = node.Advertise<gz::msgs::Double>("/probe/joint_cmd");
  bool ok = node.Subscribe("/probe/scan", scan);
  ok = node.Subscribe("/world/native_probe/clock", clockMessage) && ok;
  ok = node.Subscribe("/probe/joint", joint) && ok;
  if (!ok || !command) return 2;
  { std::lock_guard<std::mutex> lock(output); std::cout << "{\"kind\":\"ready\"}\n" << std::flush; }
  std::string line;
  while (std::getline(std::cin,line)) {
    if (line.size()>1024) { std::cerr << "Oversized command\n"; return 3; }
    if (line == "{\"stop\":true}") {
      gz::msgs::ServerControl request;
      request.set_stop(true);
      gz::msgs::Boolean reply;
      bool accepted = false;
      bool executed = node.Request("/server_control", request, 3000u, reply, accepted);
      std::lock_guard<std::mutex> lock(output);
      std::cout << "{\"kind\":\"server_stop\",\"executed\":" << (executed?"true":"false")
                << ",\"accepted\":" << ((accepted && reply.data())?"true":"false") << "}\n" << std::flush;
      continue;
    }
    gz::msgs::Double message;
    auto status = google::protobuf::util::JsonStringToMessage(line,&message);
    if (!status.ok() || !std::isfinite(message.data()) || std::abs(message.data())>2) {
      std::cerr << "Invalid bounded joint command\n"; return 4;
    }
    bool published = command.Publish(message);
    std::lock_guard<std::mutex> lock(output);
    std::cout << "{\"kind\":\"command_ack\",\"data\":" << message.data()
              << ",\"published\":" << (published ? "true" : "false") << "}\n" << std::flush;
  }
  node.Unsubscribe("/probe/scan");
  node.Unsubscribe("/world/native_probe/clock");
  node.Unsubscribe("/probe/joint");
  return 0;
}
