#include <atomic>
#include <chrono>
#include <cmath>
#include <example_interfaces/action/fibonacci.hpp>
#include <example_interfaces/srv/add_two_ints.hpp>
#include <iomanip>
#include <iostream>
#include <limits>
#include <mutex>
#include <rclcpp/rclcpp.hpp>
#include <rclcpp_action/rclcpp_action.hpp>
#include <rosm_interop_interfaces/action/work.hpp>
#include <rosm_interop_interfaces/msg/packet.hpp>
#include <rosm_interop_interfaces/srv/echo.hpp>
#include <sstream>
#include <std_msgs/msg/string.hpp>
#include <thread>
#include <unistd.h>
using namespace std::chrono_literals;
using Packet = rosm_interop_interfaces::msg::Packet;
using Echo = rosm_interop_interfaces::srv::Echo;
using Work = rosm_interop_interfaces::action::Work;
using String = std_msgs::msg::String;
using Add = example_interfaces::srv::AddTwoInts;
using Fib = example_interfaces::action::Fibonacci;
using Clock = std::chrono::steady_clock;
std::string role, peer, case_name;
std::mutex output_mutex;
uint64_t log_count = 0;
std::string quote(const std::string &s) {
  std::ostringstream o;
  o << '"';
  for (unsigned char c : s) {
    if (c == '"' || c == '\\')
      o << '\\' << c;
    else if (c < 32)
      o << "\\u" << std::hex << std::setw(4) << std::setfill('0') << int(c)
        << std::dec;
    else
      o << c;
  }
  o << '"';
  return o.str();
}
std::string j(const std::string &s) { return quote(s); }
std::string j(bool x) { return x ? "true" : "false"; }
template <class T, std::enable_if_t<std::is_integral_v<T>, int> = 0>
std::string j(T n) {
  return std::to_string(n);
}
std::string j(double x) {
  if (std::isnan(x))
    return quote("NaN");
  if (std::isinf(x))
    return quote(x > 0 ? "+Infinity" : "-Infinity");
  if (x == 0 && std::signbit(x))
    return quote("-0");
  std::ostringstream o;
  o << std::setprecision(17) << x;
  return o.str();
}
std::string
obj(std::initializer_list<std::pair<std::string, std::string>> fields) {
  std::string s = "{";
  for (auto &f : fields) {
    if (s.size() > 1)
      s += ",";
    s += quote(f.first) + ":" + f.second;
  }
  return s + "}";
}
std::string j(const rosm_interop_interfaces::msg::Nested &n);
template <class T> std::string array(const T &xs) {
  std::string s = "[";
  for (auto &x : xs) {
    if (s.size() > 1)
      s += ",";
    s += j(x);
  }
  return s + "]";
}
std::string j(const rosm_interop_interfaces::msg::Nested &n) {
  return obj({{"text", j(n.text)}, {"edges", array(n.edges)}});
}
std::string j(const Packet &p) {
  return obj({{"sequence", j(p.sequence)},
              {"origin", j(p.origin)},
              {"inner", j(p.inner)},
              {"nested", array(p.nested)},
              {"fixed", array(p.fixed)},
              {"bounded", array(p.bounded)},
              {"label", j(p.label)},
              {"labels", array(p.labels)},
              {"samples", array(p.samples)},
              {"lower", j(p.lower)},
              {"upper", j(p.upper)},
              {"flag", j(p.flag)}});
}
std::string j(const String &m) { return obj({{"data", j(m.data)}}); }
std::string j(const Add::Request &m) {
  return obj({{"a", j(m.a)}, {"b", j(m.b)}});
}
std::string j(const Add::Response &m) { return obj({{"sum", j(m.sum)}}); }
std::string j(const Echo::Request &m) {
  return obj({{"operation_id", j(m.operation_id)}, {"payload", j(m.payload)}});
}
std::string j(const Echo::Response &m) {
  return obj({{"operation_id", j(m.operation_id)},
              {"payload", j(m.payload)},
              {"sum", j(m.sum)}});
}
std::string j(const Fib::Goal &m) { return obj({{"order", j(m.order)}}); }
std::string j(const Fib::Feedback &m) {
  return obj({{"sequence", array(m.sequence)}});
}
std::string j(const Fib::Result &m) {
  return obj({{"sequence", array(m.sequence)}});
}
std::string j(const Work::Goal &m) {
  return obj({{"operation_id", j(m.operation_id)},
              {"payload", j(m.payload)},
              {"mode", j(m.mode)}});
}
std::string j(const Work::Feedback &m) {
  return obj({{"operation_id", j(m.operation_id)},
              {"payload", j(m.payload)},
              {"stage", j(m.stage)}});
}
std::string j(const Work::Result &m) {
  return obj({{"operation_id", j(m.operation_id)},
              {"payload", j(m.payload)},
              {"outcome", j(m.outcome)}});
}
void log(
    const std::string &event,
    std::initializer_list<std::pair<std::string, std::string>> fields = {}) {
  auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(
                Clock::now().time_since_epoch())
                .count();
  std::string s = obj({{"event", j(event)},
                       {"role", j(role)},
                       {"pid", j(getpid())},
                       {"monotonic_ns", j(ns)}});
  s.pop_back();
  for (auto &f : fields)
    s += "," + quote(f.first) + ":" + f.second;
  std::lock_guard<std::mutex> lock(output_mutex);
  ++log_count;
  std::cout << s << "}" << std::endl;
}
std::string qos(const rclcpp::QoS &qos) {
  auto q = qos.get_rmw_qos_profile();
  return obj(
      {{"reliability", j(int(q.reliability))},
       {"durability", j(int(q.durability))},
       {"history", j(int(q.history))},
       {"depth", j(q.depth)},
       {"deadline_ns", j(q.deadline.sec * 1000000000ULL + q.deadline.nsec)},
       {"lifespan_ns", j(q.lifespan.sec * 1000000000ULL + q.lifespan.nsec)},
       {"liveliness", j(int(q.liveliness))},
       {"lease_ns", j(q.liveliness_lease_duration.sec * 1000000000ULL +
                      q.liveliness_lease_duration.nsec)}});
}
Packet packet(uint64_t seq, const std::string &origin) {
  Packet p;
  p.sequence = seq;
  p.origin = origin;
  p.inner.text = "nested café";
  p.inner.edges = {-32768, 32767};
  rosm_interop_interfaces::msg::Nested n;
  n.text = "";
  n.edges = {0, -1};
  p.nested.push_back(n);
  n.text = "robot 🤖";
  n.edges = {17, 23};
  p.nested.push_back(n);
  p.fixed = {INT32_MIN, 0, INT32_MAX};
  p.bounded = {0, 127, 255, 42};
  p.label = "bounded";
  p.labels = {"", "left", "café", "robot 🤖"};
  p.samples = {-0.0,     1.25,      std::numeric_limits<double>::quiet_NaN(),
               INFINITY, -INFINITY, std::numeric_limits<double>::denorm_min()};
  p.lower = INT64_MIN;
  p.upper = UINT64_MAX;
  p.flag = true;
  return p;
}
std::string op(const std::string &kind, int i) {
  return role + "/" + kind + "/" + std::to_string(i);
}
int order(int i) {
  return i < 5    ? 6 + i
         : i < 10 ? 101 + i - 5
         : i < 15 ? -1 - (i - 10)
                  : -11 - (i - 15);
}
template <class Future> auto wait(Future f) {
  if (f.wait_for(10s) != std::future_status::ready)
    throw std::runtime_error("ROS future deadline");
  return f.get();
}

class Peer : public rclcpp::Node {
  rclcpp::Publisher<String>::SharedPtr sp;
  rclcpp::Publisher<Packet>::SharedPtr cp;
  rclcpp::Subscription<String>::SharedPtr ss;
  rclcpp::Subscription<Packet>::SharedPtr cs;
  rclcpp::Service<Add>::SharedPtr sa;
  rclcpp::Service<Echo>::SharedPtr ce;
  rclcpp::Client<Add>::SharedPtr ac;
  rclcpp::Client<Echo>::SharedPtr ec;
  rclcpp_action::Server<Fib>::SharedPtr fs;
  rclcpp_action::Server<Work>::SharedPtr ws;
  rclcpp_action::Client<Fib>::SharedPtr fc;
  rclcpp_action::Client<Work>::SharedPtr wc;
  std::atomic<int> received{0};

public:
  Peer() : Node("interop_" + role) {
    auto own = "/" + case_name + "/" + role;
    auto other = "/" + case_name + "/" + peer;
    auto qos = rclcpp::QoS(1000).reliable();
    sp = create_publisher<String>(own + "/standard/topic", qos);
    cp = create_publisher<Packet>(own + "/custom/topic", qos);
    ss = create_subscription<String>(
        other + "/standard/topic", qos, [this](String::ConstSharedPtr m) {
          ++received;
          log("topic_receive",
              {{"kind", j(std::string("standard"))}, {"payload", j(*m)}});
        });
    cs = create_subscription<Packet>(
        other + "/custom/topic", qos, [this](Packet::ConstSharedPtr m) {
          ++received;
          log("topic_receive",
              {{"kind", j(std::string("custom"))}, {"payload", j(*m)}});
        });
    sa = create_service<Add>(
        own + "/standard/service",
        [](Add::Request::SharedPtr req, Add::Response::SharedPtr res) {
          res->sum = req->a + req->b;
          log("service_server", {{"kind", j(std::string("standard"))},
                                 {"request", j(*req)},
                                 {"response", j(*res)}});
        });
    ce = create_service<Echo>(
        own + "/custom/service",
        [](Echo::Request::SharedPtr req, Echo::Response::SharedPtr res) {
          res->operation_id = req->operation_id;
          res->payload = req->payload;
          res->sum = req->payload.sequence + 1000;
          log("service_server", {{"kind", j(std::string("custom"))},
                                 {"request", j(*req)},
                                 {"response", j(*res)}});
        });
    ac = create_client<Add>(other + "/standard/service");
    ec = create_client<Echo>(other + "/custom/service");
    fs = make_server<Fib>(own + "/standard/action", "standard");
    ws = make_server<Work>(own + "/custom/action", "custom");
    fc = rclcpp_action::create_client<Fib>(this, other + "/standard/action");
    wc = rclcpp_action::create_client<Work>(this, other + "/custom/action");
    log("ready",
        {{"local_entities", "true"},
         {"domain", j(std::string(std::getenv("ROS_DOMAIN_ID")))},
         {"implementation", j(std::string("upstream rclcpp/rclcpp_action"))}});
  }
  template <class A>
  typename rclcpp_action::Server<A>::SharedPtr
  make_server(const std::string &name, const std::string &kind) {
    return rclcpp_action::create_server<A>(
        this, name,
        [kind](const rclcpp_action::GoalUUID &id,
               std::shared_ptr<const typename A::Goal> goal) {
          bool reject;
          if constexpr (std::is_same_v<A, Fib>)
            reject = goal->order >= -5 && goal->order < 0;
          else
            reject = goal->mode == 2;
          log("action_goal_server", {{"kind", j(kind)},
                                     {"uuid", array(id)},
                                     {"goal", j(*goal)},
                                     {"accepted", j(!reject)}});
          return reject ? rclcpp_action::GoalResponse::REJECT
                        : rclcpp_action::GoalResponse::ACCEPT_AND_EXECUTE;
        },
        [kind](auto gh) {
          log("action_cancel_server",
              {{"kind", j(kind)}, {"uuid", array(gh->get_goal_id())}});
          return rclcpp_action::CancelResponse::ACCEPT;
        },
        [kind](auto gh) {
          std::thread([kind, gh] { execute<A>(kind, gh); }).detach();
        });
  }
  template <class A>
  static void execute(const std::string &kind,
                      std::shared_ptr<rclcpp_action::ServerGoalHandle<A>> gh) {
    auto goal = gh->get_goal();
    auto result = std::make_shared<typename A::Result>();
    auto fb = std::make_shared<typename A::Feedback>();
    bool cancel, abort;
    if constexpr (std::is_same_v<A, Fib>) {
      fb->sequence = {0, 1};
      result->sequence = {0, 1};
      cancel = goal->order >= 100;
      abort = goal->order <= -11;
    } else {
      fb->operation_id = goal->operation_id;
      fb->payload = goal->payload;
      fb->stage = 1;
      result->operation_id = goal->operation_id;
      result->payload = goal->payload;
      cancel = goal->mode == 1;
      abort = goal->mode == 3;
    }
    gh->publish_feedback(fb);
    auto until = Clock::now() + (cancel ? 5000ms : 80ms);
    while (Clock::now() < until && !gh->is_canceling())
      std::this_thread::sleep_for(5ms);
    int status = 4;
    if (gh->is_canceling()) {
      status = 5;
      if constexpr (std::is_same_v<A, Work>)
        result->outcome = 5;
      gh->canceled(result);
    } else if (abort) {
      status = 6;
      if constexpr (std::is_same_v<A, Work>)
        result->outcome = 6;
      gh->abort(result);
    } else {
      if constexpr (std::is_same_v<A, Fib>) {
        for (int i = 1; i < goal->order; ++i) {
          auto &s = result->sequence;
          s.push_back(s[s.size() - 1] + s[s.size() - 2]);
        }
      } else
        result->outcome = 4;
      gh->succeed(result);
    }
    log("action_result_server", {{"kind", j(kind)},
                                 {"uuid", array(gh->get_goal_id())},
                                 {"status", j(status)},
                                 {"result", j(*result)}});
  }
  void endpoints() {
    std::string topics = "[";
    for (auto &[name, types] : get_topic_names_and_types()) {
      if (name.rfind("/" + case_name + "/", 0) != 0)
        continue;
      for (auto direction :
           {std::string("publisher"), std::string("subscription")}) {
        auto infos = direction == "publisher"
                         ? get_publishers_info_by_topic(name)
                         : get_subscriptions_info_by_topic(name);
        for (auto &x : infos) {
          auto q = x.qos_profile().get_rmw_qos_profile();
          auto qos = obj(
              {{"reliability", j(int(q.reliability))},
               {"durability", j(int(q.durability))},
               {"history", j(int(q.history))},
               {"depth", j(q.depth)},
               {"deadline_ns",
                j(q.deadline.sec * 1000000000ULL + q.deadline.nsec)},
               {"lifespan_ns",
                j(q.lifespan.sec * 1000000000ULL + q.lifespan.nsec)},
               {"liveliness", j(int(q.liveliness))},
               {"lease_ns", j(q.liveliness_lease_duration.sec * 1000000000ULL +
                              q.liveliness_lease_duration.nsec)}});
          if (topics.size() > 1)
            topics += ",";
          topics += obj({{"name", j(name)},
                         {"types", array(types)},
                         {"direction", j(direction)},
                         {"node", j(x.node_name())},
                         {"gid", array(x.endpoint_gid())},
                         {"qos", qos}});
        }
      }
    }
    topics += "]";
    std::string services = "[";
    for (auto &[name, types] : get_service_names_and_types()) {
      if (services.size() > 1)
        services += ",";
      services += "[" + j(name) + "," + array(types) + "]";
    }
    services += "]";
    log("endpoints",
        {{"topics", topics},
         {"services", services},
         {"service_qos",
          obj({{"standard_server_response_publisher",
                qos(sa->get_response_publisher_actual_qos())},
               {"standard_server_request_subscription",
                qos(sa->get_request_subscription_actual_qos())},
               {"custom_server_response_publisher",
                qos(ce->get_response_publisher_actual_qos())},
               {"custom_server_request_subscription",
                qos(ce->get_request_subscription_actual_qos())},
               {"standard_client_request_publisher",
                qos(ac->get_request_publisher_actual_qos())},
               {"standard_client_response_subscription",
                qos(ac->get_response_subscription_actual_qos())},
               {"custom_client_request_publisher",
                qos(ec->get_request_publisher_actual_qos())},
               {"custom_client_response_subscription",
                qos(ec->get_response_subscription_actual_qos())}})}});
  }
  template <class A>
  void action(typename rclcpp_action::Client<A>::SharedPtr client,
              const std::string &kind, int i) {
    typename A::Goal goal;
    auto id = op(kind + "/action", i);
    if constexpr (std::is_same_v<A, Fib>)
      goal.order = order(i);
    else {
      goal.operation_id = id;
      goal.payload = packet(i, role);
      goal.mode = i / 5;
    }
    log("action_request",
        {{"kind", j(kind)}, {"operation_id", j(id)}, {"goal", j(goal)}});
    typename rclcpp_action::Client<A>::SendGoalOptions options;
    options.feedback_callback = [kind, id](auto gh, auto fb) {
      log("action_feedback", {{"kind", j(kind)},
                              {"operation_id", j(id)},
                              {"uuid", array(gh->get_goal_id())},
                              {"feedback", j(*fb)}});
    };
    auto gh = wait(client->async_send_goal(goal, options));
    log("action_response",
        {{"kind", j(kind)},
         {"operation_id", j(id)},
         {"accepted", j(bool(gh))},
         {"uuid", gh ? array(gh->get_goal_id()) : "null"},
         {"uuid_note",
          j(std::string(gh ? "upstream goal handle"
                           : "unavailable: upstream client returns null handle "
                             "for rejected goal"))}});
    if (!gh)
      return;
    if (i / 5 == 1) {
      std::this_thread::sleep_for(30ms);
      auto cr = wait(client->async_cancel_goal(gh));
      std::string ids = "[";
      for (auto &x : cr->goals_canceling) {
        if (ids.size() > 1)
          ids += ",";
        ids += array(x.goal_id.uuid);
      }
      ids += "]";
      log("action_cancel", {{"kind", j(kind)},
                            {"operation_id", j(id)},
                            {"return_code", j(cr->return_code)},
                            {"goals", ids}});
    }
    auto result = wait(client->async_get_result(gh));
    log("action_result", {{"kind", j(kind)},
                          {"operation_id", j(id)},
                          {"uuid", array(result.goal_id)},
                          {"status", j(int(result.code))},
                          {"result", j(*result.result)}});
  }
  void work(int count, bool negative) {
    auto until = Clock::now() + (negative ? 3s : 10s);
    bool matched = false;
    while (Clock::now() < until) {
      matched = sp->get_subscription_count() > 0 &&
                cp->get_subscription_count() > 0 && ac->service_is_ready() &&
                ec->service_is_ready() && fc->action_server_is_ready() &&
                wc->action_server_is_ready();
      if (matched)
        break;
      std::this_thread::sleep_for(20ms);
    }
    endpoints();
    if (negative) {
      log("isolation",
          {{"peer_discovered", j(matched)},
           {"received", j(received.load())},
           {"subscriptions", "[" + j(sp->get_subscription_count()) + "," +
                                 j(cp->get_subscription_count()) + "]"},
           {"services", "[" + j(ac->service_is_ready()) + "," +
                            j(ec->service_is_ready()) + "]"},
           {"actions", "[" + j(fc->action_server_is_ready()) + "," +
                           j(wc->action_server_is_ready()) + "]"}});
      return;
    }
    if (!matched)
      throw std::runtime_error("peer discovery exceeded 10 seconds");
    log("discovered");
    for (int i = 0; i < 100; ++i) {
      auto a = std::make_shared<Add::Request>();
      a->a = i;
      a->b = 1000 + i;
      log("service_request", {{"kind", j(std::string("standard"))},
                              {"operation_id", j(op("standard/service", i))},
                              {"request", j(*a)}});
      auto ar = wait(ac->async_send_request(a));
      log("service_response", {{"kind", j(std::string("standard"))},
                               {"operation_id", j(op("standard/service", i))},
                               {"response", j(*ar)}});
      auto e = std::make_shared<Echo::Request>();
      e->operation_id = op("custom/service", i);
      e->payload = packet(i, role);
      log("service_request", {{"kind", j(std::string("custom"))},
                              {"operation_id", j(e->operation_id)},
                              {"request", j(*e)}});
      auto er = wait(ec->async_send_request(e));
      log("service_response", {{"kind", j(std::string("custom"))},
                               {"operation_id", j(e->operation_id)},
                               {"response", j(*er)}});
    }
    for (int i = 0; i < 20; ++i) {
      action<Fib>(fc, "standard", i);
      action<Work>(wc, "custom", i);
    }
    auto start = Clock::now();
    for (int i = 0; i < count; ++i) {
      std::this_thread::sleep_until(start + std::chrono::milliseconds(i * 10));
      String s;
      s.data =
          obj({{"sequence", j(i)},
               {"origin", j(role)},
               {"text", j(std::string("ROSM fixture | café | robot 🤖"))}});
      auto p = packet(i, role);
      sp->publish(s);
      log("topic_publish",
          {{"kind", j(std::string("standard"))}, {"payload", j(s)}});
      cp->publish(p);
      log("topic_publish",
          {{"kind", j(std::string("custom"))}, {"payload", j(p)}});
    }
    log("published",
        {{"count", j(count)},
         {"elapsed",
          j(std::chrono::duration<double>(Clock::now() - start).count())}});
    until = Clock::now() + 30s;
    while (received < 2 * count && Clock::now() < until)
      std::this_thread::sleep_for(20ms);
    std::this_thread::sleep_for(200ms);
    log("complete", {{"received", j(received.load())}});
  }
};
int main(int argc, char **argv) {
  int count = 10000;
  bool negative = false;
  for (int i = 1; i < argc; ++i) {
    std::string x = argv[i];
    if (x == "--role")
      role = argv[++i];
    else if (x == "--peer")
      peer = argv[++i];
    else if (x == "--case")
      case_name = argv[++i];
    else if (x == "--count")
      count = std::stoi(argv[++i]);
    else if (x == "--negative")
      negative = true;
    else
      throw std::runtime_error("unknown argument: " + x);
  }
  rclcpp::init(argc, argv);
  auto node = std::make_shared<Peer>();
  rclcpp::executors::MultiThreadedExecutor executor(rclcpp::ExecutorOptions(),
                                                    4);
  executor.add_node(node);
  std::thread spin([&] { executor.spin(); });
  int status = 0;
  try {
    node->work(count, negative);
  } catch (const std::exception &e) {
    log("failure", {{"error", j(std::string(e.what()))}});
    status = 1;
  }
  executor.cancel();
  spin.join();
  rclcpp::shutdown();
  log("capture_complete", {{"records_written", j(log_count)}});
  std::cout.flush();
  if (!std::cout)
    status = 74;
  return status;
}
