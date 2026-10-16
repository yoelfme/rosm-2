#include <gz/transport/Node.hh>
#include <gz/msgs/contacts.pb.h>
#include <gz/msgs/image.pb.h>
#include <gz/msgs/imu.pb.h>
#include <gz/msgs/laserscan.pb.h>
#include <gz/msgs/model.pb.h>
#include <gz/msgs/pose_v.pb.h>

#include <atomic>
#include <chrono>
#include <cmath>
#include <csignal>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <thread>
#include <unordered_set>

namespace {
volatile std::sig_atomic_t stop = 0;
std::mutex mutex;
std::ofstream samples;
std::filesystem::path outdir;
unsigned rgbSaved = 0;
std::unordered_set<std::string> headersWritten;
void signalHandler(int) { stop = 1; }
double stamp(const gz::msgs::Header &header) {
  return header.stamp().sec() + header.stamp().nsec() * 1e-9;
}
void header(const std::string &kind, const gz::msgs::Header &value) {
  if (headersWritten.insert(kind).second) {
    std::ofstream output(outdir / "headers.txt", std::ios::app);
    output << kind << "\n" << value.DebugString() << "\n";
  }
}
void scan(const gz::msgs::LaserScan &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  header("scan", msg.header());
  double center = msg.ranges_size() ? msg.ranges(msg.ranges_size()/2) : NAN;
  samples << "scan," << stamp(msg.header()) << ',' << msg.ranges_size()
          << ',' << center << ',' << msg.angle_min() << ',' << msg.angle_max()
          << ',' << msg.range_min() << ',' << msg.range_max() << '\n';
}
void rgb(const gz::msgs::Image &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  header("rgb", msg.header());
  unsigned rowStride = msg.step();
  const auto offset = (msg.height()/2) * rowStride + (msg.width()/2) * 3;
  const bool valid = msg.width() == 96 && msg.height() == 64 && rowStride >= 288
      && msg.data().size() >= static_cast<size_t>(rowStride)*msg.height()
      && msg.pixel_format_type() == gz::msgs::PixelFormatType::RGB_INT8;
  const auto *data = reinterpret_cast<const unsigned char *>(msg.data().data());
  samples << "rgb," << stamp(msg.header()) << ',' << msg.width() << ','
          << msg.height() << ',' << static_cast<int>(msg.pixel_format_type())
          << ',' << msg.data().size() << ',' << (valid ? data[offset] : -1)
          << ',' << (valid ? data[offset+1] : -1) << ',' << (valid ? data[offset+2] : -1)
          << '\n';
  if (valid && rgbSaved++ == 0) {
    std::ofstream image(outdir / "rgb-first.ppm", std::ios::binary);
    image << "P6\n" << msg.width() << ' ' << msg.height() << "\n255\n";
    for (unsigned y = 0; y < msg.height(); ++y)
      image.write(msg.data().data()+y*rowStride, msg.width()*3);
  }
}
void depth(const gz::msgs::Image &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  header("depth", msg.header());
  float center = NAN;
  const bool valid = msg.width() == 96 && msg.height() == 64 && msg.step() >= 384
      && msg.data().size() >= static_cast<size_t>(msg.step())*msg.height()
      && msg.pixel_format_type() == gz::msgs::PixelFormatType::R_FLOAT32;
  if (valid) {
    size_t offset = (msg.height()/2)*msg.step()+(msg.width()/2)*sizeof(float);
    std::memcpy(&center, msg.data().data()+offset, sizeof(float));
  }
  samples << "depth," << stamp(msg.header()) << ',' << msg.width() << ','
          << msg.height() << ',' << static_cast<int>(msg.pixel_format_type())
          << ',' << msg.data().size() << ',' << center << '\n';
}
void imu(const gz::msgs::IMU &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  header("imu", msg.header());
  const auto &a = msg.linear_acceleration();
  const auto &w = msg.angular_velocity();
  samples << "imu," << stamp(msg.header()) << ',' << a.x() << ',' << a.y()
          << ',' << a.z() << ',' << w.x() << ',' << w.y() << ',' << w.z() << '\n';
}
void pose(const gz::msgs::Pose_V &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  for (const auto &p : msg.pose()) {
    if (p.name() == "falling")
      samples << "pose," << stamp(msg.header()) << ',' << p.position().x()
              << ',' << p.position().y() << ',' << p.position().z() << '\n';
  }
}
void contact(const gz::msgs::Contacts &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  samples << "contact," << stamp(msg.header()) << ',' << msg.contact_size() << '\n';
}
void joint(const gz::msgs::Model &msg) {
  std::lock_guard<std::mutex> lock(mutex);
  for (const auto &j : msg.joint()) {
    if (j.name() == "hinge")
      samples << "joint," << stamp(msg.header()) << ',' << j.axis1().position()
              << ',' << j.axis1().velocity() << '\n';
  }
}
}

int main(int argc, char **argv) {
  if (argc != 2) { std::cerr << "Usage: sensor-observer OUTPUT_DIRECTORY\n"; return 2; }
  outdir = argv[1];
  std::filesystem::create_directories(outdir);
  samples.open(outdir / "samples.csv");
  samples << std::setprecision(12);
  if (!samples) return 3;
  std::signal(SIGINT, signalHandler);
  std::signal(SIGTERM, signalHandler);
  gz::transport::Node node;
  bool ok = node.Subscribe("/probe/scan", scan);
  ok = node.Subscribe("/probe/rgb", rgb) && ok;
  ok = node.Subscribe("/probe/depth", depth) && ok;
  ok = node.Subscribe("/probe/imu", imu) && ok;
  ok = node.Subscribe("/world/native_probe/dynamic_pose/info", pose) && ok;
  ok = node.Subscribe("/probe/contact", contact) && ok;
  ok = node.Subscribe("/probe/joint", joint) && ok;
  if (!ok) { std::cerr << "Subscribe registration failed\n"; return 4; }
  std::cout << "READY\n" << std::flush;
  const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(50);
  while (!stop && std::chrono::steady_clock::now() < deadline)
    std::this_thread::sleep_for(std::chrono::milliseconds(100));
  node.Unsubscribe("/probe/scan");
  node.Unsubscribe("/probe/rgb");
  node.Unsubscribe("/probe/depth");
  node.Unsubscribe("/probe/imu");
  node.Unsubscribe("/world/native_probe/dynamic_pose/info");
  node.Unsubscribe("/probe/contact");
  node.Unsubscribe("/probe/joint");
  samples.flush();
  return stop ? 0 : 5;
}
