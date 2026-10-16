// Independent reference instrumentation: reads upstream Physics, never candidate state.
#include <chrono>
#include <fstream>
#include <stdexcept>
#include <json/json.h>
#include <unistd.h>
#include <dart/constraint/ContactConstraint.hpp>
#include <gz/plugin/Register.hh>
#include <gz/sim/System.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/Collision.hh>
#include <gz/sim/components/ContactSensorData.hh>
#include <gz/sim/components/Gravity.hh>
#include <gz/sim/components/Inertial.hh>
#include <gz/sim/components/Link.hh>
#include <gz/sim/components/Model.hh>
#include <gz/sim/components/Name.hh>
#include <gz/sim/components/ParentEntity.hh>
#include <gz/sim/components/Physics.hh>
#include <gz/sim/components/PhysicsEnginePlugin.hh>
#include <gz/sim/components/Pose.hh>
#include <gz/sim/components/LinearVelocity.hh>
#include <sdf/Physics.hh>
namespace rosm {
namespace sim = gz::sim;
namespace c = sim::components;
Json::Value vector(const gz::math::Vector3d &v) {
  Json::Value a(Json::arrayValue); for (int i=0;i<3;++i) a.append(v[i]); return a;
}
class ReferenceObserver final : public sim::System, public sim::ISystemConfigure,
    public sim::ISystemPreUpdate, public sim::ISystemPostUpdate {
  sim::Entity world{}, link{}, collision{}, observation{};
  std::string modelName, effectivePath, mapsPath;
  std::ofstream stream;
  Json::StreamWriterBuilder writer;
  bool first{true};
 public:
  void Configure(const sim::Entity &entity, const std::shared_ptr<const sdf::Element> &sdf,
                 sim::EntityComponentManager &, sim::EventManager &) override {
    world=entity; modelName=sdf->Get<std::string>("model_name");
    stream.open(sdf->Get<std::string>("output_path"));
    stream.exceptions(std::ios::badbit | std::ios::failbit);
    effectivePath=sdf->Get<std::string>("effective_path");
    mapsPath=sdf->Get<std::string>("maps_path");
    writer["indentation"]=""; writer["precision"]=17;
  }
  void PreUpdate(const sim::UpdateInfo &, sim::EntityComponentManager &ecm) override {
    if (!link) {
      auto model=ecm.EntityByComponents(c::Model(),c::Name(modelName));
      link=ecm.EntityByComponents(c::Link(),c::ParentEntity(model),c::Name("body"));
      collision=ecm.EntityByComponents(c::Collision(),c::ParentEntity(link));
      if (!model || !link || !collision) throw std::runtime_error("missing monitored body");
      // Identity-offset nonphysical child requests fresh LinkFrameDataAtOffset each step.
      observation=ecm.CreateEntity();
      ecm.CreateComponent(observation,c::Name("reference_observation"));
      ecm.CreateComponent(observation,c::Pose(gz::math::Pose3d::Zero));
      ecm.CreateComponent(observation,c::ParentEntity(link)); ecm.SetParentEntity(observation,link);
      ecm.CreateComponent(observation,c::WorldPose(sim::worldPose(link,ecm)));
      ecm.CreateComponent(observation,c::WorldLinearVelocity());
      ecm.CreateComponent(collision,c::ContactSensorData());
    }
    // Avoid cached reporting equality suppressing small changes; does not clear solver contacts.
    ecm.Component<c::ContactSensorData>(collision)->Data().Clear();
  }
  void PostUpdate(const sim::UpdateInfo &info, const sim::EntityComponentManager &ecm) override {
    if (info.paused) return;
    if (first) {
      Json::Value effective;
      effective["physics_engine"]=ecm.Component<c::PhysicsEnginePlugin>(world)->Data();
      auto physics=ecm.Component<c::Physics>(world)->Data();
      effective["max_step_size_s"]=physics.MaxStepSize();
      effective["real_time_factor"]=physics.RealTimeFactor();
      effective["max_contacts"]=physics.MaxContacts();
      // Physics.hh also declares these two serialized components.
      effective["solver"]=ecm.Component<c::PhysicsSolver>(world)->Data();
      effective["collision_detector"]=ecm.Component<c::PhysicsCollisionDetector>(world)->Data();
      effective["gravity_world_m_s2"]=vector(ecm.Component<c::Gravity>(world)->Data());
      effective["mass_kg"]=ecm.Component<c::Inertial>(link)->Data().MassMatrix().Mass();
      effective["inertia_diagonal_kg_m2"]=vector(ecm.Component<c::Inertial>(link)->Data().MassMatrix().DiagonalMoments());
      effective["contact_constraint"]["error_allowance_m"]=dart::constraint::ContactConstraint::getErrorAllowance();
      effective["contact_constraint"]["error_reduction_parameter"]=dart::constraint::ContactConstraint::getErrorReductionParameter();
      effective["contact_constraint"]["max_error_reduction_velocity_m_s"]=dart::constraint::ContactConstraint::getMaxErrorReductionVelocity();
      effective["contact_constraint"]["constraint_force_mixing"]=dart::constraint::ContactConstraint::getConstraintForceMixing();
      effective["pid"]=getpid(); effective["ppid"]=getppid();
      effective["model_name"]=modelName; effective["link_entity"]=Json::UInt64(link);
      effective["collision_entity"]=Json::UInt64(collision);
      effective["observation_entity"]=Json::UInt64(observation);
      effective["settings_provenance"]="ECM values passed by Physics to pinned DART backend; loaded backend library and source mapping retained";
      std::ofstream(effectivePath) << Json::writeString(writer,effective) << '\n';
      std::ifstream maps("/proc/self/maps"); std::ofstream(mapsPath) << maps.rdbuf();
      first=false;
    }
    Json::Value row;
    row["schema_version"]=1;
    row["iteration"]=Json::UInt64(info.iterations);
    row["sim_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());
    row["dt_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.dt).count());
    row["wall_monotonic_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count());
    row["frame"]="world"; row["length_unit"]="m"; row["time_unit"]="ns";
    row["velocity_unit"]="m/s"; row["contact_depth_unit"]="m"; row["contact_force_unit"]="N";
    auto pose=ecm.Component<c::WorldPose>(observation)->Data();
    row["position"]=vector(pose.Pos());
    row["quaternion_wxyz"]=Json::Value(Json::arrayValue);
    for (auto v:{pose.Rot().W(),pose.Rot().X(),pose.Rot().Y(),pose.Rot().Z()}) row["quaternion_wxyz"].append(v);
    row["linear_velocity"]=vector(ecm.Component<c::WorldLinearVelocity>(observation)->Data());
    row["entity"]=Json::UInt64(link);
    row["contacts"]=Json::Value(Json::arrayValue);
    for (const auto &contact:ecm.Component<c::ContactSensorData>(collision)->Data().contact()) {
      Json::Value entry;
      entry["collision1"]=contact.collision1().name(); entry["collision2"]=contact.collision2().name();
      entry["collision1_id"]=Json::UInt64(contact.collision1().id());
      entry["collision2_id"]=Json::UInt64(contact.collision2().id());
      entry["points"]=Json::Value(Json::arrayValue);
      for (int i=0;i<contact.position_size();++i) {
        Json::Value point;
        const auto &p=contact.position(i); point["position"]=vector({p.x(),p.y(),p.z()});
        point["depth"]=i<contact.depth_size()?Json::Value(contact.depth(i)):Json::nullValue;
        if (i<contact.normal_size()) { const auto &n=contact.normal(i); point["normal_raw"]=vector({n.x(),n.y(),n.z()}); }
        if (i<contact.wrench_size()) { const auto &f=contact.wrench(i).body_1_wrench().force(); point["force_raw"]=vector({f.x(),f.y(),f.z()}); }
        entry["points"].append(point);
      }
      row["contacts"].append(entry);
    }
    stream << Json::writeString(writer,row) << '\n'; stream.flush();
  }
};
}
GZ_ADD_PLUGIN(rosm::ReferenceObserver,gz::sim::System,gz::sim::ISystemConfigure,gz::sim::ISystemPreUpdate,gz::sim::ISystemPostUpdate)
