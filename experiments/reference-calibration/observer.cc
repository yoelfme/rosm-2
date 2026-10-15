// Disposable observer for the pinned Gazebo 8.15.0 / DART reference.
// It creates only reporting components. No commands or physics settings change.
#include <gz/plugin/Register.hh>
#include <gz/sim/EntityComponentManager.hh>
#include <gz/sim/Link.hh>
#include <gz/sim/System.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/AngularAcceleration.hh>
#include <gz/sim/components/AngularVelocity.hh>
#include <gz/sim/components/Collision.hh>
#include <gz/sim/components/ContactSensorData.hh>
#include <gz/sim/components/Gravity.hh>
#include <gz/sim/components/Joint.hh>
#include <gz/sim/components/JointForce.hh>
#include <gz/sim/components/JointPosition.hh>
#include <gz/sim/components/JointVelocity.hh>
#include <gz/sim/components/JointVelocityCmd.hh>
#include <gz/sim/components/LinearAcceleration.hh>
#include <gz/sim/components/LinearVelocity.hh>
#include <gz/sim/components/Link.hh>
#include <gz/sim/components/Model.hh>
#include <gz/sim/components/CanonicalLink.hh>
#include <gz/sim/components/Name.hh>
#include <gz/sim/components/ParentEntity.hh>
#include <gz/sim/components/Pose.hh>
#include <json/json.h>
#include <zlib.h>

#include <chrono>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <map>
#include <set>
#include <stdexcept>
#include <string>
#include <vector>

namespace rosm2
{
namespace sim = gz::sim;
namespace comp = gz::sim::components;
using Entity = sim::Entity;
using ECM = sim::EntityComponentManager;

// JSON null means unavailable; IEEE non-finite values retain their identity.
Json::Value Number(double value)
{
  if (std::isnan(value)) return "NaN";
  if (!std::isfinite(value)) return value > 0 ? "Infinity" : "-Infinity";
  return value;
}

Json::Value Vector(const gz::math::Vector3d &value)
{
  Json::Value out(Json::arrayValue);
  for (unsigned i = 0; i < 3; ++i) out.append(Number(value[i]));
  return out;
}

Json::Value Vector(const gz::msgs::Vector3d &value)
{
  return Vector(gz::math::Vector3d(value.x(), value.y(), value.z()));
}

Json::Value Pose(const gz::math::Pose3d &value)
{
  Json::Value out;
  out["position_m"] = Vector(value.Pos());
  auto &q = out["quaternion_wxyz"] = Json::Value(Json::arrayValue);
  for (double entry : {value.Rot().W(), value.Rot().X(),
                       value.Rot().Y(), value.Rot().Z()}) q.append(Number(entry));
  return out;
}

template<class Component>
void Enable(ECM &ecm, Entity entity)
{
  if (!ecm.Component<Component>(entity)) ecm.CreateComponent(entity, Component());
}

template<class Component>
Json::Value JointValue(const ECM &ecm, Entity entity)
{
  const auto *value = ecm.Component<Component>(entity);
  if (!value) return Json::nullValue;
  Json::Value out(Json::arrayValue);
  for (double entry : value->Data()) out.append(Number(entry));
  return out;
}

std::string Name(const ECM &ecm, Entity entity)
{
  const auto *name = ecm.Component<comp::Name>(entity);
  return name ? name->Data() : "";
}

class CalibrationObserver final : public sim::System,
    public sim::ISystemConfigure,
    public sim::ISystemConfigurePriority,
    public sim::ISystemPreUpdate,
    public sim::ISystemPostUpdate
{
 public:
  ~CalibrationObserver() override
  {
    if (this->output) gzclose(this->output);
  }
  // DiffDrive writes commands in PreUpdate at default priority 0; Physics
  // consumes and zeroes those commands in Update. Snapshot them in between.
  sim::System::PriorityType ConfigurePriority() override { return 100; }

  void Configure(const Entity &entity,
      const std::shared_ptr<const sdf::Element> &sdf,
      ECM &, sim::EventManager &) override
  {
    this->world = entity;
    if (!sdf->HasElement("output_path"))
      throw std::runtime_error("CalibrationObserver requires output_path");
    this->output = gzopen(sdf->Get<std::string>("output_path").c_str(), "wb6");
    if (!this->output) throw std::runtime_error("Cannot open observer gzip output");
    this->statusPath = sdf->Get<std::string>("status_path", "").first;
    this->recordContacts = sdf->Get<bool>("record_contacts", true).first;
    this->samplePeriodNs = sdf->Get<int>("sample_period_ns", 1000000).first;
    this->fullRateAfterNs = sdf->Get<uint64_t>("full_rate_after_ns", 0).first;
    if (this->samplePeriodNs <= 0)
      throw std::runtime_error("sample_period_ns must be positive");
    this->modelName = sdf->Get<std::string>("model_name", "turtlebot3_burger").first;
    this->imuLinkName = sdf->Get<std::string>("imu_link_name", "imu_link").first;
    this->writer["indentation"] = "";
    this->writer["precision"] = 17;
  }

  void PreUpdate(const sim::UpdateInfo &, ECM &ecm) override
  {
    if (this->model == sim::kNullEntity) this->Discover(ecm);
    // Physics::contactsEql omits penetration depth and uses 1e-6 tolerances
    // for other fields. Clear only components that this observer created so
    // Physics fills a fresh complete contact report on this step. This changes
    // reporting state only, never the physics engine's contacts or forces.
    for (const auto entity : this->ownedContacts)
      ecm.Component<comp::ContactSensorData>(entity)->Data().Clear();
    this->commands.clear();
    for (const auto &[name, entity] : this->joints)
      this->commands[name] = JointValue<comp::JointVelocityCmd>(ecm, entity);
  }

  void PostUpdate(const sim::UpdateInfo &info, const ECM &ecm) override
  {
    if (info.paused || this->model == sim::kNullEntity) return;
    const auto simNs =
        std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count();
    const auto dtNs =
        std::chrono::duration_cast<std::chrono::nanoseconds>(info.dt).count();
    const bool warmup = simNs >= 0 &&
        static_cast<uint64_t>(simNs) < this->fullRateAfterNs;
    const int64_t recordPeriodNs = warmup ? 5000000 : this->samplePeriodNs;
    const bool includeContacts = this->recordContacts && !warmup;
    if (dtNs <= 0 || recordPeriodNs % dtNs != 0)
      throw std::runtime_error("sample_period_ns must be a multiple of physics dt");
    // Status observes physics every100 iterations independently of record cadence.
    if (info.iterations % 100 == 0 && !this->statusPath.empty())
      this->WriteStatus(info, ecm);
    if (this->emittedFirst && simNs % recordPeriodNs != 0) return;
    this->emittedFirst = true;
    Json::Value record;
    record["schema_version"] = 1;
    record["sim_ns"] = Json::Int64(simNs);
    record["dt_ns"] = Json::Int64(dtNs);
    record["sample_period_ns"] = Json::Int64(recordPeriodNs);
    record["requested_sample_period_ns"] = Json::Int64(this->samplePeriodNs);
    record["full_rate_after_ns"] = Json::UInt64(this->fullRateAfterNs);
    record["recording_phase"] = warmup ? "warmup" : "full";
    record["record_contacts"] = includeContacts;
    record["configured_record_contacts"] = this->recordContacts;
    record["iteration"] = Json::UInt64(info.iterations);
    record["paused"] = info.paused;
    record["model"]["entity"] = Json::UInt64(this->model);
    record["model"]["name"] = this->modelName;
    const auto *canonical = ecm.Component<comp::ModelCanonicalLink>(this->model);
    const auto canonicalObservation = canonical ? this->Observation(canonical->Data())
                                                : sim::kNullEntity;
    const auto *canonicalWorld = ecm.Component<comp::WorldPose>(canonicalObservation);
    const auto *canonicalRelative = canonical
        ? ecm.Component<comp::Pose>(canonical->Data()) : nullptr;
    if (canonicalWorld && canonicalRelative)
    {
      record["model"]["pose"] = Pose(
          canonicalWorld->Data() * canonicalRelative->Data().Inverse());
      record["model"]["pose_source"] = "canonical link zero-offset observation";
    }
    else
    {
      record["model"]["pose"] = Pose(sim::worldPose(this->model, ecm));
      record["model"]["pose_source"] = "ECM hierarchy; may cache sub-threshold motion";
    }
    const auto *gravity = ecm.Component<comp::Gravity>(this->world);
    record["gravity_world_m_s2"] = gravity ? Vector(gravity->Data()) : Json::Value();
    record["links"] = Json::Value(Json::objectValue);
    const auto baseLink = this->links.find("base_link");
    record["links"]["base_link"] = baseLink == this->links.end() ? Json::Value()
        : this->Body(ecm, baseLink->second);
    record["imu"] = this->Body(ecm, this->imu);
    const auto lidarBody = this->Body(ecm, this->lidar);
    record["lidar"] = Json::nullValue;
    if (!lidarBody.isNull())
      for (const auto &key : {"entity", "name", "pose", "pose_source"})
        record["lidar"][key] = lidarBody[key];
    record["body_output_profile"] = "base_imu_full_lidar_pose";
    record["joints"] = Json::Value(Json::objectValue);
    for (const auto &[name, entity] : this->joints)
    {
      auto &joint = record["joints"][name];
      joint["entity"] = Json::UInt64(entity);
      joint["position_rad"] = JointValue<comp::JointPosition>(ecm, entity);
      joint["velocity_rad_s"] = JointValue<comp::JointVelocity>(ecm, entity);
      joint["velocity_command_rad_s"] = this->commands.at(name);
      joint["force_nm"] = Json::nullValue;
      joint["force_unavailable_reason"] =
          "Physics 8.15.0 does not populate JointForce; actual motor effort unobserved";
      joint["command_phase"] = "PreUpdate priority 100, before Physics Update";
    }
    record["contacts"] = includeContacts ? this->Contacts(ecm) : Json::Value();
    if (includeContacts)
    {
      record["contact_availability"]["source"] = "ContactSensorData, pinned dartsim";
      record["contact_availability"]["monitored_robot_collisions"] =
          Json::UInt64(this->collisions.size());
      record["contact_availability"]["freshly_requested_collisions"] =
          Json::UInt64(this->ownedContacts.size());
      record["contact_availability"]["force_assignment"] =
          "unavailable: Physics.cc reorders collision labels without flipping raw force/normal";
      record["contact_availability"]["torque"] =
          "unavailable: Physics.cc does not populate contact torque";
      record["contact_availability"]["impulse"] =
          "unavailable: ContactSensorData reports force, not solver impulse";
      record["contact_availability"]["empty_contacts"] =
          "no reported contacts for monitored robot collisions at this step";
    }
    else
      record["contact_availability"]["reason"] =
          warmup ? "omitted during declared warmup; physics contacts unchanged"
                 : "disabled for this condition; physics contacts unchanged";
    const auto encoded = Json::writeString(this->writer, record) + '\n';
    if (gzwrite(this->output, encoded.data(), encoded.size()) !=
        static_cast<int>(encoded.size()))
      throw std::runtime_error("CalibrationObserver gzip write failed");
    // Flush every 100 steps for live progress without storing uncompressed data.
    // A clean server shutdown is still required to write the gzip footer.
    if (info.iterations % 100 == 0)
    {
      if (gzflush(this->output, Z_SYNC_FLUSH) != Z_OK)
        throw std::runtime_error("CalibrationObserver gzip flush failed");
    }
  }

 private:
  void WriteStatus(const sim::UpdateInfo &info, const ECM &ecm)
  {
    Json::Value status;
    status["sim_ns"] = Json::Int64(
        std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());
    status["iteration"] = Json::UInt64(info.iterations);
    const auto base = this->links.find("base_link");
    status["base"] = base == this->links.end() ? Json::Value()
                                               : this->Body(ecm, base->second);
    const auto temporary = this->statusPath + ".tmp";
    std::ofstream stream(temporary);
    stream.exceptions(std::ios::badbit | std::ios::failbit);
    stream << Json::writeString(this->writer, status) << '\n';
    stream.close();
    if (std::rename(temporary.c_str(), this->statusPath.c_str()) != 0)
      throw std::runtime_error("CalibrationObserver status rename failed");
  }

  void EnableBody(ECM &ecm, Entity entity)
  {
    if (entity == sim::kNullEntity) return;
    if (!ecm.Component<comp::WorldPose>(entity))
      ecm.CreateComponent(entity, comp::WorldPose(sim::worldPose(entity, ecm)));
    Enable<comp::WorldLinearVelocity>(ecm, entity);
    Enable<comp::WorldAngularVelocity>(ecm, entity);
    Enable<comp::WorldLinearAcceleration>(ecm, entity);
    Enable<comp::WorldAngularAcceleration>(ecm, entity);
  }

  void Discover(ECM &ecm)
  {
    this->model = ecm.EntityByComponents(comp::Model(), comp::Name(this->modelName));
    if (this->model == sim::kNullEntity) return;
    // Enable reporting for all links, including possible static contact partners.
    // Updating report components does not alter dynamics, noise, or sensor rates.
    std::vector<Entity> allLinks;
    ecm.Each<comp::Link, comp::Name, comp::ParentEntity>(
        [&](Entity entity, const comp::Link *, const comp::Name *name,
            const comp::ParentEntity *parent)
        {
          this->EnableBody(ecm, entity);
          allLinks.push_back(entity);
          if (parent->Data() == this->model) this->links[name->Data()] = entity;
          return true;
        });
    // Link report components may be cached until ChangedLinks sees enough pose
    // movement. Physics updates non-link child frames directly from physical
    // LinkFrameDataAtOffset every step, so use identity-offset observation
    // frames for fresh link-origin kinematics. These entities have no physical,
    // rendering, collision, joint, or sensor component and cannot affect dynamics.
    for (const auto link : allLinks)
    {
      const auto observation = ecm.CreateEntity();
      ecm.CreateComponent(observation,
          comp::Name("rosm2_calibration_origin_" + std::to_string(link)));
      ecm.CreateComponent(observation, comp::Pose(gz::math::Pose3d::Zero));
      ecm.CreateComponent(observation, comp::ParentEntity(link));
      ecm.SetParentEntity(observation, link);
      this->EnableBody(ecm, observation);
      this->observations[link] = observation;
    }
    auto imuLink = this->links.find(this->imuLinkName);
    if (imuLink != this->links.end())
      this->imu = ecm.EntityByComponents(comp::Name("tb3_imu"),
                                        comp::ParentEntity(imuLink->second));
    auto lidarLink = this->links.find("base_scan");
    if (lidarLink != this->links.end())
      this->lidar = ecm.EntityByComponents(comp::Name("hls_lfcd_lds"),
                                          comp::ParentEntity(lidarLink->second));
    this->EnableBody(ecm, this->imu);
    this->EnableBody(ecm, this->lidar);
    for (const auto &name : {"wheel_left_joint", "wheel_right_joint"})
    {
      const auto entity = ecm.EntityByComponents(comp::Joint(), comp::Name(name),
                                               comp::ParentEntity(this->model));
      if (entity == sim::kNullEntity) continue;
      this->joints[name] = entity;
      Enable<comp::JointPosition>(ecm, entity);
      Enable<comp::JointVelocity>(ecm, entity);
    }
    if (this->recordContacts) ecm.Each<comp::Collision, comp::ParentEntity>(
        [&](Entity entity, const comp::Collision *, const comp::ParentEntity *parent)
        {
          for (const auto &[name, link] : this->links)
          {
            (void)name;
            if (parent->Data() == link)
            {
              if (!ecm.Component<comp::ContactSensorData>(entity))
                this->ownedContacts.push_back(entity);
              Enable<comp::ContactSensorData>(ecm, entity);
              this->collisions.push_back(entity);
              break;
            }
          }
          return true;
        });
  }

  template<class Component>
  void BodyVector(Json::Value &body, const char *worldKey, const char *bodyKey,
      const ECM &ecm, Entity entity, const gz::math::Pose3d &pose) const
  {
    const auto *value = ecm.Component<Component>(entity);
    body[worldKey] = value ? Vector(value->Data()) : Json::Value();
    body[bodyKey] = value ? Vector(pose.Rot().RotateVectorReverse(value->Data()))
                          : Json::Value();
    if (!value) body["missing_components"].append(worldKey);
  }

  Json::Value Body(const ECM &ecm, Entity entity) const
  {
    if (entity == sim::kNullEntity) return Json::nullValue;
    Json::Value body;
    body["entity"] = Json::UInt64(entity);
    body["name"] = Name(ecm, entity);
    const auto measurement = this->Observation(entity);
    body["measurement_entity"] = Json::UInt64(measurement);
    body["missing_components"] = Json::Value(Json::arrayValue);
    const auto *worldPose = ecm.Component<comp::WorldPose>(measurement);
    const auto pose = worldPose ? worldPose->Data() : sim::worldPose(measurement, ecm);
    body["pose"] = Pose(pose);
    body["pose_source"] = measurement != entity
        ? "Physics LinkFrameDataAtOffset via zero-offset observation entity"
        : (worldPose ? "Physics LinkFrameDataAtOffset at sensor pose"
                     : "composed Pose hierarchy");
    this->BodyVector<comp::WorldLinearVelocity>(body, "linear_velocity_world_m_s",
        "linear_velocity_body_m_s", ecm, measurement, pose);
    this->BodyVector<comp::WorldAngularVelocity>(body, "angular_velocity_world_rad_s",
        "angular_velocity_body_rad_s", ecm, measurement, pose);
    this->BodyVector<comp::WorldLinearAcceleration>(body, "linear_acceleration_world_m_s2",
        "linear_acceleration_body_m_s2", ecm, measurement, pose);
    this->BodyVector<comp::WorldAngularAcceleration>(body, "angular_acceleration_world_rad_s2",
        "angular_acceleration_body_rad_s2", ecm, measurement, pose);
    return body;
  }

  Json::Value Collision(const ECM &ecm, Entity entity) const
  {
    Json::Value result;
    result["entity"] = Json::UInt64(entity);
    result["name"] = sim::scopedName(entity, ecm, "::", false);
    const auto *parent = ecm.Component<comp::ParentEntity>(entity);
    result["link_entity"] = parent ? Json::Value(Json::UInt64(parent->Data()))
                                    : Json::Value();
    result["link_name"] = parent ? Name(ecm, parent->Data()) : "";
    return result;
  }

  std::optional<gz::math::Vector3d> PointVelocity(
      const ECM &ecm, Entity collision, const gz::math::Vector3d &point) const
  {
    const auto *parent = ecm.Component<comp::ParentEntity>(collision);
    if (!parent) return {};
    const auto entity = this->Observation(parent->Data());
    const auto *pose = ecm.Component<comp::WorldPose>(entity);
    const auto *linear = ecm.Component<comp::WorldLinearVelocity>(entity);
    const auto *angular = ecm.Component<comp::WorldAngularVelocity>(entity);
    if (!pose || !linear || !angular) return {};
    return linear->Data() + angular->Data().Cross(point - pose->Data().Pos());
  }

  Entity Observation(Entity entity) const
  {
    const auto observation = this->observations.find(entity);
    return observation == this->observations.end() ? entity : observation->second;
  }

  Json::Value Contacts(const ECM &ecm) const
  {
    Json::Value output(Json::arrayValue);
    std::set<std::pair<Entity, Entity>> seen;
    for (const auto entity : this->collisions)
    {
      const auto *data = ecm.Component<comp::ContactSensorData>(entity);
      if (!data) continue;
      for (const auto &contact : data->Data().contact())
      {
        const Entity c1 = contact.collision1().id(), c2 = contact.collision2().id();
        if (!seen.insert(std::minmax(c1, c2)).second) continue;
        Json::Value pair;
        pair["collision1"] = this->Collision(ecm, c1);
        pair["collision2"] = this->Collision(ecm, c2);
        pair["points"] = Json::Value(Json::arrayValue);
        for (int i = 0; i < contact.position_size(); ++i)
        {
          Json::Value point;
          const auto &position = contact.position(i);
          const gz::math::Vector3d xyz(position.x(), position.y(), position.z());
          point["position_world_m"] = Vector(xyz);
          point["normal_world_raw"] = i < contact.normal_size()
              ? Vector(contact.normal(i)) : Json::Value();
          point["depth_m"] = i < contact.depth_size()
              ? Number(contact.depth(i)) : Json::Value();
          point["force_world_raw_n"] = Json::nullValue;
          if (i < contact.wrench_size() && contact.wrench(i).has_body_1_wrench() &&
              contact.wrench(i).body_1_wrench().has_force())
            point["force_world_raw_n"] = Vector(contact.wrench(i).body_1_wrench().force());
          point["force_on_collision1_world_n"] = Json::nullValue;
          point["torque_world_nm"] = Json::nullValue;
          point["impulse_world_ns"] = Json::nullValue;
          const auto v1 = this->PointVelocity(ecm, c1, xyz);
          const auto v2 = this->PointVelocity(ecm, c2, xyz);
          point["point_velocity1_world_m_s"] = v1 ? Vector(*v1) : Json::Value();
          point["point_velocity2_world_m_s"] = v2 ? Vector(*v2) : Json::Value();
          point["relative_tangential_speed_m_s"] = Json::nullValue;
          if (v1 && v2 && i < contact.normal_size())
          {
            const auto &n = contact.normal(i);
            gz::math::Vector3d normal(n.x(), n.y(), n.z());
            if (normal.Length() > 0 && std::isfinite(normal.Length()))
            {
              normal.Normalize();
              const auto relative = *v1 - *v2;
              point["relative_tangential_speed_m_s"] =
                  Number((relative - normal * relative.Dot(normal)).Length());
            }
          }
          pair["points"].append(point);
        }
        output.append(pair);
      }
    }
    return output;
  }

  Entity world{sim::kNullEntity}, model{sim::kNullEntity};
  Entity imu{sim::kNullEntity}, lidar{sim::kNullEntity};
  std::string modelName, imuLinkName;
  std::map<std::string, Entity> links, joints;
  std::map<Entity, Entity> observations;
  std::vector<Entity> collisions, ownedContacts;
  std::map<std::string, Json::Value> commands;
  std::string statusPath;
  bool recordContacts{true}, emittedFirst{false};
  int64_t samplePeriodNs{1000000};
  uint64_t fullRateAfterNs{0};
  gzFile output{nullptr};
  Json::StreamWriterBuilder writer;
};
}  // namespace rosm2

GZ_ADD_PLUGIN(rosm2::CalibrationObserver, gz::sim::System,
    gz::sim::ISystemConfigure, gz::sim::ISystemConfigurePriority,
    gz::sim::ISystemPreUpdate, gz::sim::ISystemPostUpdate)
