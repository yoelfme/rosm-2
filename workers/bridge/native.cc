// Typed native Gazebo scalar bridge. No ROS dependency enters this closure.
#include <array>
#include <cmath>
#include <deque>
#include <fstream>
#include <gz/msgs/clock.pb.h>
#include <gz/msgs/imu.pb.h>
#include <gz/msgs/model.pb.h>
#include <gz/msgs/odometry.pb.h>
#include <gz/msgs/pose_v.pb.h>
#include <gz/msgs/twist.pb.h>
#include <gz/transport/Node.hh>
#include <iostream>
#include <json/json.h>
#include <map>
#include <mutex>
#include <sstream>
#include <stdexcept>
#include <unistd.h>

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
uint64_t stamp(const gz::msgs::Time &t) {
  if (t.sec() < 0 || t.nsec() < 0 || t.nsec() >= 1000000000)
    throw std::runtime_error("invalid native simulation stamp");
  return uint64_t(t.sec()) * 1000000000 + t.nsec();
}
struct Mapping {
  Json::Value config;
  std::deque<Json::Value> queue;
  uint64_t received = 0, published = 0, dropped = 0, lastStamp = 0;
};
struct State {
  std::mutex mutex;
  std::map<std::string, Mapping> mappings;
  std::string failure;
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
    if (m.queue.size() >= m.config["qos"]["depth"].asUInt()) {
      if (m.config["qos"]["reliability"].asString() == "reliable") {
        failure = "reliable native queue saturated: " + id;
        return;
      }
      m.queue.pop_front();
      ++m.dropped;
    }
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
  try {
    std::ifstream file(argv[1]);
    Json::Value source;
    file >> source;
    State state;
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
      } else if (kind == "twist") {
        auto publisher = node.Advertise<gz::msgs::Twist>(topic);
        if (!publisher)
          throw std::runtime_error("native Twist advertise failed");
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
        auto found = publishers.find(id);
        if (found == publishers.end())
          throw std::runtime_error("unknown command mapping");
        if (!found->second.HasConnections())
          throw std::runtime_error("native command endpoint has no subscriber");
        gz::msgs::Twist msg;
        const auto &data = packet["data"];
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
    emit(error);
    return 1;
  }
}
