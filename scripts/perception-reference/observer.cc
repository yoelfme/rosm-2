#include "render_readback.hh"
#include "processing.hh"
// Reference-only kinematic occluder and independent native pose/engine observation.
#include <chrono>
#include <fstream>
#include <stdexcept>
#include <json/json.h>
#include <zlib.h>
#include <dart/constraint/ContactConstraint.hpp>
#include <gz/plugin/Register.hh>
#include <gz/sim/System.hh>
#include <gz/sim/Model.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/Gravity.hh>
#include <gz/sim/components/Model.hh>
#include <gz/sim/components/Name.hh>
#include <gz/sim/components/ParentEntity.hh>
#include <gz/sim/components/Physics.hh>
#include <gz/sim/components/PhysicsEnginePlugin.hh>
#include <gz/sim/components/Pose.hh>
namespace rosm {
namespace sim=gz::sim; namespace c=sim::components;
Json::Value pose(const gz::math::Pose3d &v) {
 Json::Value o;
 for(auto x:{v.Pos().X(),v.Pos().Y(),v.Pos().Z()})o["position_m"].append(x);
 for(auto x:{v.Rot().W(),v.Rot().X(),v.Rot().Y(),v.Rot().Z()})o["quaternion_wxyz"].append(x);
 return o;
}
class PerceptionObserver final:public sim::System,public sim::ISystemConfigure,public sim::ISystemPreUpdate,public sim::ISystemPostUpdate {
 sim::Entity world{},rig{},occluder{};
 gzFile output{};Json::StreamWriterBuilder writer;bool first{true};
 ProcessingObservation processing;
 RenderReadback render;
 public:
 ~PerceptionObserver() override {if(output)gzclose(output);}
 void Configure(const sim::Entity &e,const std::shared_ptr<const sdf::Element> &,sim::EntityComponentManager &,sim::EventManager &events) override {
  render.Configure(events);
  world=e;writer["indentation"]="";writer["precision"]=17;
  output=gzopen("/evidence/truth.jsonl.gz","wb1");if(!output)throw std::runtime_error("cannot capture truth");
 }
 void PreUpdate(const sim::UpdateInfo &info,sim::EntityComponentManager &ecm) override {
  if(!rig){rig=ecm.EntityByComponents(c::Model(),c::Name("sensor_rig"));occluder=ecm.EntityByComponents(c::Model(),c::Name("occluder"));}
  if(info.paused)return;
  const double t=std::chrono::duration<double>(info.simTime).count();
  sim::Model(occluder).SetWorldPoseCmd(ecm,{1.51,-.85+.25*t,1.3,0,0,0});
 }
 void PostUpdate(const sim::UpdateInfo &info,const sim::EntityComponentManager &ecm) override {
  if(info.paused||!rig)return;
  processing.Begin(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());
  if(first){
   Json::Value e;e["engine"]=ecm.Component<c::PhysicsEnginePlugin>(world)->Data();e["solver"]=ecm.Component<c::PhysicsSolver>(world)->Data();e["collision_detector"]=ecm.Component<c::PhysicsCollisionDetector>(world)->Data();auto p=ecm.Component<c::Physics>(world)->Data();e["step_s"]=p.MaxStepSize();e["real_time_factor"]=p.RealTimeFactor();e["max_contacts"]=p.MaxContacts();for(auto x:{ecm.Component<c::Gravity>(world)->Data().X(),ecm.Component<c::Gravity>(world)->Data().Y(),ecm.Component<c::Gravity>(world)->Data().Z()})e["gravity_m_s2"].append(x);
   e["contact_constraint"]["error_allowance_m"]=dart::constraint::ContactConstraint::getErrorAllowance();e["contact_constraint"]["error_reduction_parameter"]=dart::constraint::ContactConstraint::getErrorReductionParameter();e["contact_constraint"]["max_error_reduction_velocity_m_s"]=dart::constraint::ContactConstraint::getMaxErrorReductionVelocity();e["contact_constraint"]["constraint_force_mixing"]=dart::constraint::ContactConstraint::getConstraintForceMixing();
   std::ofstream("/evidence/effective.json")<<Json::writeString(writer,e)<<'\n';first=false;
  }
  // Keep final maps after rendering has initialized, not only first physics update.
  if(info.iterations%1000==0){std::ifstream maps("/proc/self/maps");std::ofstream("/evidence/loaded-maps.txt")<<maps.rdbuf();}
  Json::Value row;row["iteration"]=Json::UInt64(info.iterations);row["sim_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());row["dt_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.dt).count());row["frame"]="world";
  row["rig"]=pose(sim::worldPose(rig,ecm));row["occluder"]=pose(sim::worldPose(occluder,ecm));
  auto line=Json::writeString(writer,row)+"\n";if(gzwrite(output,line.data(),line.size())!=int(line.size()))throw std::runtime_error("truth write failed");
  processing.End();
 }
};
}
GZ_ADD_PLUGIN(rosm::PerceptionObserver,gz::sim::System,gz::sim::ISystemConfigure,gz::sim::ISystemPreUpdate,gz::sim::ISystemPostUpdate)
