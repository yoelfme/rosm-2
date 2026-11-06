// Typed native Gazebo scalar bridge. No ROS dependency enters this closure.
#include <array>
#include <chrono>
#include <cmath>
#include <cstring>
#include <deque>
#include <fcntl.h>
#include <fstream>
#include <gz/msgs/camera_info.pb.h>
#include <gz/msgs/clock.pb.h>
#include <gz/msgs/image.pb.h>
#include <gz/msgs/imu.pb.h>
#include <gz/msgs/int32.pb.h>
#include <gz/msgs/laserscan.pb.h>
#include <gz/msgs/model.pb.h>
#include <gz/msgs/navsat.pb.h>
#include <gz/msgs/odometry.pb.h>
#include <gz/msgs/pointcloud_packed.pb.h>
#include <gz/msgs/pose_v.pb.h>
#include <gz/msgs/stringmsg.pb.h>
#include <gz/msgs/twist.pb.h>
#include <gz/transport/Node.hh>
#include <iostream>
#include <json/json.h>
#include <map>
#include <mutex>
#include <sstream>
#include <stdexcept>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#include <vector>

Json::Value number(uint64_t n) { return Json::Value(Json::UInt64(n)); }
Json::Value vector(const gz::msgs::Vector3d &v) {
  Json::Value a(Json::arrayValue);
  for (auto x : {v.x(), v.y(), v.z()})
    a.append(x);
  return a;
}
Json::Value quaternion(const gz::msgs::Quaternion &v) {
  Json::Value a = vector(gz::msgs::Vector3d());
  a[0] = v.x();
  a[1] = v.y();
  a[2] = v.z();
  a.append(v.w());
  return a;
}
// The header's frame_id entry, "" when absent; the ROS side uses it when the
// mapping declares no frame_id (#322).
std::string frame(const gz::msgs::Header &header) {
  for (const auto &entry : header.data())
    if (entry.key() == "frame_id" && entry.value_size() == 1)
      return entry.value(0);
  return "";
}
Json::Value array(const google::protobuf::RepeatedField<double> &values) {
  Json::Value a(Json::arrayValue);
  for (auto x : values)
    a.append(x);
  return a;
}
uint64_t stamp(const gz::msgs::Time &t) {
  if (t.sec() < 0 || t.nsec() < 0 || t.nsec() >= 1000000000)
    throw std::runtime_error("invalid native simulation stamp");
  return uint64_t(t.sec()) * 1000000000 + t.nsec();
}
struct Mapping {
  Json::Value config;
  std::deque<Json::Value> queue;
  uint64_t received = 0, published = 0, dropped = 0, lastStamp = 0;
  uint64_t full = 0; // consecutive samples that found no free buffer (#215)
  // A full reliable queue's drops since its last log line, and that line's time (#311).
  uint64_t unlogged = 0;
  std::chrono::steady_clock::time_point logged{};
};
// A bulk mapping's ring (#213): the buffers the session created, mapped
// read-write; lease[i] is the lease the ROS side still holds on buffer i,
// 0 when it is free. A leased buffer is never written.
struct Ring {
  unsigned char *data = nullptr;
  size_t buffers = 0, maxBytes = 0;
  std::vector<uint64_t> lease;
  uint64_t nextLease = 0;
  bool released = false; // the consumer has shown it releases (#215)
  Ring(const std::string &name, const Json::Value &bulk)
      : buffers(bulk["buffers"].asUInt()), maxBytes(bulk["max_bytes"].asUInt()),
        lease(buffers, 0) {
    int fd = shm_open(name.c_str(), O_RDWR, 0);
    if (fd < 0)
      throw std::runtime_error("bulk ring open failed: " + name);
    struct stat st{};
    auto length = off_t(buffers * maxBytes);
    if (fstat(fd, &st) != 0 || st.st_size < length ||
        st.st_size > length + sysconf(_SC_PAGESIZE)) {
      close(fd);
      throw std::runtime_error("bulk ring length mismatch: " + name);
    }
    auto p = mmap(nullptr, buffers * maxBytes, PROT_READ | PROT_WRITE,
                  MAP_SHARED, fd, 0);
    close(fd);
    if (p == MAP_FAILED)
      throw std::runtime_error("bulk ring map failed: " + name);
    data = static_cast<unsigned char *>(p);
  }
  size_t leased() const {
    size_t n = 0;
    for (auto l : lease)
      n += l != 0;
    return n;
  }
};
struct State {
  std::mutex mutex;
  std::map<std::string, Mapping> mappings;
  std::map<std::string, Ring> rings;
  // failureMapping names the mapping of a saturation fault; the failure
  // line carries it as "mapping" so the window tags that ring by id.
  std::string failure, failureMapping, evidence;
  // A full queue drops its oldest message and counts it, like a ROS
  // KEEP_LAST publisher of that depth, whatever the reliability (#311). A
  // reliable mapping's drops are logged, at most one line a second per
  // mapping; a best-effort mapping's drops are the throttle of a fast
  // source (a 1 kHz clock) and only counted. Called with the mutex held.
  void dropOldest(const std::string &id, Mapping &m) {
    m.queue.pop_front();
    ++m.dropped;
    if (m.config["qos"]["reliability"].asString() != "reliable")
      return;
    ++m.unlogged;
    auto now = std::chrono::steady_clock::now();
    if (now - m.logged < std::chrono::seconds(1))
      return;
    std::cerr << "bridge: full reliable queue " << id << " (depth "
              << m.config["qos"]["depth"].asUInt() << ") dropped its oldest "
              << m.unlogged << " message(s); " << m.dropped
              << " dropped in all" << std::endl;
    m.unlogged = 0;
    m.logged = now;
  }
  // The scan's float32 rows (ranges, then intensities when present) go into
  // a free buffer. The full-ring policy (#215): no free buffer drops the
  // newest sample and counts it; a reliable mapping faults after
  // bulk.fault_after consecutive full rings, counted only once the ring has
  // been released once (the startup window, when the first ROS exchange
  // waits for rclpy, is not saturation). A full queue drops its oldest
  // message (dropOldest).
  void laser(const std::string &id, const gz::msgs::LaserScan &msg,
             uint64_t generation) {
    std::lock_guard<std::mutex> lock(mutex);
    auto &m = mappings.at(id);
    ++m.received;
    auto time = stamp(msg.header().stamp());
    if (time < m.lastStamp) {
      failure = "simulation time moved backwards without new bridge generation";
      return;
    }
    m.lastStamp = time;
    size_t count = msg.ranges_size(), rows = msg.intensities_size() ? 2 : 1;
    if (count == 0 || (rows == 2 && size_t(msg.intensities_size()) != count)) {
      failure = "native laser scan intensities disagree with ranges: " + id;
      return;
    }
    for (double v : {msg.angle_min(), msg.angle_max(), msg.angle_step(),
                     msg.range_min(), msg.range_max()})
      if (!std::isfinite(v)) {
        failure = "nonfinite native laser scan scalar: " + id;
        return;
      }
    std::vector<float> values;
    values.reserve(rows * count);
    for (auto r : msg.ranges())
      values.push_back(float(r));
    for (auto i : msg.intensities())
      values.push_back(float(i));
    Json::Value d;
    d["kind"] = "laser_scan";
    d["shape"] = Json::arrayValue;
    d["shape"].append(number(rows));
    d["shape"].append(number(count));
    d["encoding"] = "float32";
    d["stride"] = 4;
    d["frame"] = msg.frame();
    d["generation"] = number(generation);
    d["angle_min"] = msg.angle_min();
    d["angle_max"] = msg.angle_max();
    d["angle_increment"] = msg.angle_step();
    d["time_increment"] = 0.0; // gz.msgs.LaserScan carries neither
    d["scan_time"] = 0.0;
    d["range_min"] = msg.range_min();
    d["range_max"] = msg.range_max();
    bulk(id, time, values.data(), values.size() * sizeof(float), std::move(d));
  }
  // The image's bytes go in as the camera wrote them (#214); the descriptor
  // carries [height, width], the row step and the ROS encoding of the gz
  // pixel format, and an unknown format is refused by its name.
  void image(const std::string &id, const gz::msgs::Image &msg,
             uint64_t generation) {
    std::lock_guard<std::mutex> lock(mutex);
    auto &m = mappings.at(id);
    ++m.received;
    auto time = stamp(msg.header().stamp());
    if (time < m.lastStamp) {
      failure = "simulation time moved backwards without new bridge generation";
      return;
    }
    m.lastStamp = time;
    static const std::map<gz::msgs::PixelFormatType, const char *> encodings{
        {gz::msgs::L_INT8, "mono8"},
        {gz::msgs::L_INT16, "mono16"},
        {gz::msgs::RGB_INT8, "rgb8"},
        {gz::msgs::BGR_INT8, "bgr8"},
        {gz::msgs::R_FLOAT32, "32FC1"},
        {gz::msgs::BAYER_RGGB8, "bayer_rggb8"},
        {gz::msgs::BAYER_BGGR8, "bayer_bggr8"},
        {gz::msgs::BAYER_GBRG8, "bayer_gbrg8"},
        {gz::msgs::BAYER_GRBG8, "bayer_grbg8"}};
    auto encoding = encodings.find(msg.pixel_format_type());
    if (encoding == encodings.end()) {
      failure = "unsupported native image pixel format " +
                gz::msgs::PixelFormatType_Name(msg.pixel_format_type()) + ": " +
                id;
      return;
    }
    if (msg.width() == 0 || msg.height() == 0 ||
        msg.data().size() != size_t(msg.step()) * msg.height()) {
      failure = "native image data length disagrees with step and height: " + id;
      return;
    }
    Json::Value d;
    d["kind"] = "image";
    d["shape"] = Json::arrayValue;
    d["shape"].append(number(msg.height()));
    d["shape"].append(number(msg.width()));
    d["encoding"] = encoding->second;
    d["stride"] = number(msg.step());
    d["frame"] = frame(msg.header());
    d["generation"] = number(generation);
    bulk(id, time, msg.data().data(), msg.data().size(), std::move(d));
  }
  // The cloud's bytes go in as the sensor wrote them (#322); the descriptor
  // carries [height, width], the point step as stride, the row step and the
  // fields with the ROS PointField datatype (the gz enum plus 1).
  void cloud(const std::string &id, const gz::msgs::PointCloudPacked &msg,
             uint64_t generation) {
    std::lock_guard<std::mutex> lock(mutex);
    auto &m = mappings.at(id);
    ++m.received;
    auto time = stamp(msg.header().stamp());
    if (time < m.lastStamp) {
      failure = "simulation time moved backwards without new bridge generation";
      return;
    }
    m.lastStamp = time;
    if (msg.width() == 0 || msg.height() == 0 ||
        msg.data().size() != size_t(msg.row_step()) * msg.height()) {
      failure = "native point cloud data length disagrees with row_step and height: " + id;
      return;
    }
    Json::Value d;
    d["kind"] = "point_cloud2";
    d["shape"] = Json::arrayValue;
    d["shape"].append(number(msg.height()));
    d["shape"].append(number(msg.width()));
    d["encoding"] = "bytes";
    d["stride"] = number(msg.point_step());
    d["frame"] = frame(msg.header());
    d["generation"] = number(generation);
    d["fields"] = Json::arrayValue;
    for (const auto &f : msg.field()) {
      Json::Value field;
      field["name"] = f.name();
      field["offset"] = number(f.offset());
      field["datatype"] = int(f.datatype()) + 1;
      field["count"] = number(f.count());
      d["fields"].append(field);
    }
    d["row_step"] = number(msg.row_step());
    d["is_dense"] = msg.is_dense();
    d["is_bigendian"] = msg.is_bigendian();
    bulk(id, time, msg.data().data(), msg.data().size(), std::move(d));
  }
  // A sample into the first free buffer of the mapping's ring, leased from
  // that moment, and its descriptor queued; no free buffer, or a full
  // queue, drops the newest sample and counts it (the policy's status
  // surface is #215). Called with the mutex held.
  void bulk(const std::string &id, uint64_t time, const void *bytes,
            size_t length, Json::Value d) {
    auto &m = mappings.at(id);
    auto &ring = rings.at(id);
    if (length > ring.maxBytes) {
      failure = "bulk sample exceeds max_bytes: " + id;
      return;
    }
    size_t slot = 0;
    while (slot < ring.buffers && ring.lease[slot])
      ++slot;
    // The full-ring policy (#215): no free buffer drops the newest sample
    // and counts it; a reliable mapping faults after bulk.fault_after
    // consecutive full rings, counted only once the ring has been released
    // once (the startup window, when the first ROS exchange waits for
    // rclpy, is not saturation). A full descriptor queue drops its oldest
    // descriptor and frees that buffer (#311).
    bool reliable = m.config["qos"]["reliability"].asString() == "reliable";
    if (slot == ring.buffers) {
      ++m.dropped;
      if (!ring.released)
        return;
      ++m.full;
      // Set once, at the declared count: the next exchange reads it, and
      // the samples until then keep counting.
      if (reliable && m.full == m.config["bulk"]["fault_after"].asUInt64()) {
        failure = "reliable bulk ring saturated: " + id + " after " +
                  std::to_string(m.full) +
                  " consecutive full rings; evidence " + evidence;
        failureMapping = id;
      }
      return;
    }
    m.full = 0;
    if (m.queue.size() >= m.config["qos"]["depth"].asUInt()) {
      // The oldest descriptor never reached the ROS side: its lease ends here.
      ring.lease[m.queue.front()["data"]["index"].asUInt64()] = 0;
      dropOldest(id, m);
    }
    std::memcpy(ring.data + slot * ring.maxBytes, bytes, length);
    ring.lease[slot] = ++ring.nextLease;
    d["index"] = number(slot);
    d["length"] = number(length);
    d["lease"] = number(ring.lease[slot]);
    Json::Value packet;
    packet["mapping"] = id;
    packet["sequence"] = number(m.received);
    packet["stamp_ns"] = number(time);
    packet["data"] = d;
    m.queue.push_back(std::move(packet));
  }
  void add(const std::string &id, uint64_t time, Json::Value data) {
    std::lock_guard<std::mutex> lock(mutex);
    auto &m = mappings.at(id);
    ++m.received;
    if (time < m.lastStamp) {
      failure = "simulation time moved backwards without new bridge generation";
      return;
    }
    m.lastStamp = time;
    Json::Value packet;
    packet["mapping"] = id;
    packet["sequence"] = number(m.received);
    packet["stamp_ns"] = number(time);
    packet["data"] = data;
    if (m.queue.size() >= m.config["qos"]["depth"].asUInt())
      dropOldest(id, m);
    m.queue.push_back(std::move(packet));
  }
};
int main(int argc, char **argv) {
  if (argc != 2)
    return 2;
  int output = dup(STDOUT_FILENO);
  dup2(STDERR_FILENO, STDOUT_FILENO);
  auto emit = [&](const Json::Value &value) {
    Json::StreamWriterBuilder b;
    b["indentation"] = "";
    auto text = Json::writeString(b, value) + '\n';
    if (text.size() > 65536)
      throw std::runtime_error("native bridge response exceeds bound");
    size_t offset = 0;
    while (offset < text.size()) {
      auto n = write(output, text.data() + offset, text.size() - offset);
      if (n <= 0)
        throw std::runtime_error("native bridge pipe closed");
      offset += n;
    }
  };
  State state;
  try {
    std::ifstream file(argv[1]);
    Json::Value source;
    file >> source;
    state.evidence = source["config"]["evidence"].asString();
    for (const auto &config : source["config"]["mappings"]["mappings"])
      state.mappings[config["id"].asString()].config = config;
    gz::transport::Node node;
    std::map<std::string, gz::transport::Node::Publisher> publishers;
    for (const auto &config : source["config"]["mappings"]["mappings"]) {
      auto id = config["id"].asString(), kind = config["kind"].asString(),
           topic = config["gz_topic"].asString();
      if (kind == "clock") {
        std::function<void(const gz::msgs::Clock &)> callback =
            [&, id](const auto &msg) {
              try {
                state.add(id, stamp(msg.sim()), Json::Value(Json::objectValue));
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native clock subscription failed");
      } else if (kind == "pose") {
        auto entity = config["entity"].asString();
        std::function<void(const gz::msgs::Pose_V &)> callback =
            [&, id, entity](const auto &msg) {
              try {
                unsigned matches = 0;
                for (const auto &p : msg.pose())
                  if (p.name() == entity) {
                    ++matches;
                    Json::Value data;
                    data["position"] = vector(p.position());
                    data["orientation"] = quaternion(p.orientation());
                    state.add(id, stamp(msg.header().stamp()), data);
                  }
                if (matches > 1) {
                  std::lock_guard<std::mutex> lock(state.mutex);
                  state.failure = "ambiguous native pose entity: " + entity;
                }
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native pose subscription failed");
      } else if (kind == "imu") {
        std::function<void(const gz::msgs::IMU &)> callback =
            [&, id](const auto &msg) {
              try {
                Json::Value data;
                data["frame"] = frame(msg.header());
                data["orientation"] = quaternion(msg.orientation());
                data["angular_velocity"] = vector(msg.angular_velocity());
                data["linear_acceleration"] = vector(msg.linear_acceleration());
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native IMU subscription failed");
      } else if (kind == "odometry") {
        std::function<void(const gz::msgs::Odometry &)> callback =
            [&, id](const auto &msg) {
              try {
                Json::Value data;
                data["frame"] = frame(msg.header());
                data["position"] = vector(msg.pose().position());
                data["orientation"] = quaternion(msg.pose().orientation());
                data["linear"] = vector(msg.twist().linear());
                data["angular"] = vector(msg.twist().angular());
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native odometry subscription failed");
      } else if (kind == "tf") {
        // One entry per pose with the frames its header carries (#210);
        // the ROS side refuses an empty frame, nothing is invented here.
        std::function<void(const gz::msgs::Pose_V &)> callback =
            [&, id](const auto &msg) {
              try {
                if (msg.pose_size() == 0)
                  throw std::runtime_error("native tf sample carries no pose");
                Json::Value transforms(Json::arrayValue);
                for (const auto &p : msg.pose()) {
                  Json::Value t;
                  t["frame_id"] = "";
                  t["child_frame_id"] = "";
                  for (const auto &entry : p.header().data())
                    if ((entry.key() == "frame_id" ||
                         entry.key() == "child_frame_id") &&
                        entry.value_size() == 1)
                      t[entry.key()] = entry.value(0);
                  t["translation"] = vector(p.position());
                  t["rotation"] = quaternion(p.orientation());
                  transforms.append(t);
                }
                Json::Value data;
                data["transforms"] = transforms;
                // shortcut: one stamp per packet, the first pose's; upgrade
                // when a Pose_V arrives with differing per-pose stamps.
                state.add(id, stamp(msg.pose(0).header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native tf subscription failed");
      } else if (kind == "joint_state") {
        std::function<void(const gz::msgs::Model &)> callback =
            [&, id](const auto &msg) {
              try {
                Json::Value data;
                for (const auto &key : {"name", "position", "velocity"})
                  data[key] = Json::arrayValue;
                // The first axis carries a revolute joint's state; the
                // JointStatePublisher system writes no force (effort).
                for (const auto &j : msg.joint()) {
                  data["name"].append(j.name());
                  data["position"].append(j.axis1().position());
                  data["velocity"].append(j.axis1().velocity());
                }
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native joint state subscription failed");
      } else if (kind == "laser_scan") {
        state.rings.try_emplace(id, source["rings"][id].asString(),
                                config["bulk"]);
        auto generation =
            source["config"]["identity"]["run"]["generation"].asUInt64();
        std::function<void(const gz::msgs::LaserScan &)> callback =
            [&, id, generation](const auto &msg) {
              try {
                state.laser(id, msg, generation);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native laser scan subscription failed");
      } else if (kind == "image") {
        state.rings.try_emplace(id, source["rings"][id].asString(),
                                config["bulk"]);
        auto generation =
            source["config"]["identity"]["run"]["generation"].asUInt64();
        std::function<void(const gz::msgs::Image &)> callback =
            [&, id, generation](const auto &msg) {
              try {
                state.image(id, msg, generation);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native image subscription failed");
      } else if (kind == "point_cloud2") {
        state.rings.try_emplace(id, source["rings"][id].asString(),
                                config["bulk"]);
        auto generation =
            source["config"]["identity"]["run"]["generation"].asUInt64();
        std::function<void(const gz::msgs::PointCloudPacked &)> callback =
            [&, id, generation](const auto &msg) {
              try {
                state.cloud(id, msg, generation);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native point cloud subscription failed");
      } else if (kind == "camera_info") {
        std::function<void(const gz::msgs::CameraInfo &)> callback =
            [&, id](const auto &msg) {
              try {
                static const char *models[] = {"plumb_bob",
                                               "rational_polynomial",
                                               "equidistant"};
                auto model = msg.distortion().model();
                if (model < 0 || model > 2)
                  throw std::runtime_error("unsupported native distortion model");
                Json::Value data;
                data["frame"] = frame(msg.header());
                data["width"] = number(msg.width());
                data["height"] = number(msg.height());
                data["distortion_model"] = models[model];
                data["d"] = array(msg.distortion().k());
                data["k"] = array(msg.intrinsics().k());
                data["r"] = array(msg.rectification_matrix());
                data["p"] = array(msg.projection().p());
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native camera info subscription failed");
      } else if (kind == "nav_sat_fix") {
        std::function<void(const gz::msgs::NavSat &)> callback =
            [&, id](const auto &msg) {
              try {
                Json::Value data;
                // The navsat sensor writes its frame in the message's own
                // frame_id field and none in the header.
                auto header = frame(msg.header());
                data["frame"] = header.empty() ? msg.frame_id() : header;
                data["latitude"] = msg.latitude_deg();
                data["longitude"] = msg.longitude_deg();
                data["altitude"] = msg.altitude();
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native nav sat subscription failed");
      } else if (kind == "int32_to_ros") {
        // The header stamp is 0 when the publisher sets none (#330).
        std::function<void(const gz::msgs::Int32 &)> callback =
            [&, id](const auto &msg) {
              try {
                Json::Value data;
                data["data"] = msg.data();
                state.add(id, stamp(msg.header().stamp()), data);
              } catch (const std::exception &e) {
                std::lock_guard<std::mutex> lock(state.mutex);
                state.failure = e.what();
              }
            };
        if (!node.Subscribe(topic, callback))
          throw std::runtime_error("native Int32 subscription failed");
      } else if (kind == "twist" || kind == "twist_stamped") {
        auto publisher = node.Advertise<gz::msgs::Twist>(topic);
        if (!publisher)
          throw std::runtime_error("native Twist advertise failed");
        publishers.emplace(id, publisher);
      } else if (kind == "int32") {
        auto publisher = node.Advertise<gz::msgs::Int32>(topic);
        if (!publisher)
          throw std::runtime_error("native Int32 advertise failed");
        publishers.emplace(id, publisher);
      } else if (kind == "string") {
        auto publisher = node.Advertise<gz::msgs::StringMsg>(topic);
        if (!publisher)
          throw std::runtime_error("native StringMsg advertise failed");
        publishers.emplace(id, publisher);
      } else
        throw std::runtime_error("unsupported native bridge mapping");
    }
    Json::Value ready;
    ready["ready"] = true;
    ready["pid"] = getpid();
    emit(ready);
    std::array<char, 65537> line;
    while (std::cin.getline(line.data(), line.size())) {
      Json::Value request;
      std::istringstream input(line.data());
      input >> request;
      if (!request["packets"].isArray() || request["packets"].size() > 16)
        throw std::runtime_error("native batch exceeds bound");
      std::lock_guard<std::mutex> lock(state.mutex);
      if (!state.failure.empty())
        throw std::runtime_error(state.failure);
      for (const auto &packet : request["packets"]) {
        auto id = packet["mapping"].asString();
        if (auto ring = state.rings.find(id); ring != state.rings.end()) {
          // A bulk_release: an unknown or duplicate lease is a fault.
          auto index = packet["data"]["index"].asUInt64(),
               lease = packet["data"]["lease"].asUInt64();
          if (index >= ring->second.buffers || lease == 0 ||
              ring->second.lease[index] != lease)
            throw std::runtime_error("invalid bulk lease release: " + id);
          ring->second.lease[index] = 0;
          ring->second.released = true;
          continue;
        }
        auto found = publishers.find(id);
        if (found == publishers.end())
          throw std::runtime_error("unknown command mapping");
        if (!found->second.HasConnections())
          throw std::runtime_error("native command endpoint has no subscriber");
        const auto &data = packet["data"];
        auto kind = state.mappings.at(id).config["kind"].asString();
        if (kind == "int32" || kind == "string") {
          bool sent;
          if (kind == "int32") {
            if (!data["data"].isInt())
              throw std::runtime_error("invalid Int32 field");
            gz::msgs::Int32 msg;
            msg.set_data(data["data"].asInt());
            sent = found->second.Publish(msg);
          } else {
            if (!data["data"].isString())
              throw std::runtime_error("invalid String field");
            gz::msgs::StringMsg msg;
            msg.set_data(data["data"].asString());
            sent = found->second.Publish(msg);
          }
          if (!sent)
            throw std::runtime_error("native command publish failed");
          ++state.mappings.at(id).published;
          continue;
        }
        gz::msgs::Twist msg;
        for (const auto &key : {"linear", "angular"}) {
          const auto &values = data[key];
          if (!values.isArray() || values.size() != 3)
            throw std::runtime_error("invalid Twist fields");
          for (auto value : values)
            if (!value.isNumeric() || !std::isfinite(value.asDouble()))
              throw std::runtime_error("nonfinite Twist");
          auto target = std::string(key) == "linear" ? msg.mutable_linear()
                                                     : msg.mutable_angular();
          target->set_x(values[0].asDouble());
          target->set_y(values[1].asDouble());
          target->set_z(values[2].asDouble());
        }
        if (!found->second.Publish(msg))
          throw std::runtime_error("native command publish failed");
        ++state.mappings.at(id).published;
      }
      Json::Value out;
      out["packets"] = Json::arrayValue;
      while (out["packets"].size() < 16) {
        bool any = false;
        for (auto &[id, m] : state.mappings) {
          (void)id;
          if (!m.queue.empty() && out["packets"].size() < 16) {
            out["packets"].append(m.queue.front());
            m.queue.pop_front();
            any = true;
          }
        }
        if (!any)
          break;
      }
      for (const auto &[id, m] : state.mappings) {
        auto &c = out["counters"][id];
        c["received"] = number(m.received);
        c["published"] = number(m.published);
        c["dropped"] = number(m.dropped);
        c["pending"] = number(m.queue.size());
        c["capacity"] = m.config["qos"]["depth"];
        c["reliability"] = m.config["qos"]["reliability"];
        if (auto ring = state.rings.find(id); ring != state.rings.end()) {
          // The bulk status (#215): the ring, its leases, and the run of
          // full rings against the declared fault count.
          c["leased"] = number(ring->second.leased());
          c["buffers"] = number(ring->second.buffers);
          c["max_bytes"] = number(ring->second.maxBytes);
          c["full"] = number(m.full);
          c["fault_after"] = m.config["bulk"]["fault_after"];
          c["ros_topic"] = m.config["ros_topic"];
        }
      }
      out["state"] = "connected";
      out["pid"] = getpid();
      emit(out);
    }
    if (!std::cin.eof())
      throw std::runtime_error("native input exceeds bound");
    return 0;
  } catch (const std::exception &e) {
    Json::Value error;
    error["error"] = e.what();
    if (!state.failureMapping.empty())
      error["mapping"] = state.failureMapping;
    emit(error);
    return 1;
  }
}
