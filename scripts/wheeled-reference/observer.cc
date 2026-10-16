#include "processing.hh"
// Reference-only truth instrumentation; actuation uses upstream DiffDrive transport.
#include <chrono>
#include <fstream>
#include <map>
#include <stdexcept>
#include <json/json.h>
#include <zlib.h>
#include <dart/constraint/ContactConstraint.hpp>
#include <gz/plugin/Register.hh>
#include <gz/transport/Node.hh>
#include <gz/msgs/twist.pb.h>
#include <gz/sim/System.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/Collision.hh>
#include <gz/sim/components/ContactSensorData.hh>
#include <gz/sim/components/Gravity.hh>
#include <gz/sim/components/Inertial.hh>
#include <gz/sim/components/Joint.hh>
#include <gz/sim/components/JointPosition.hh>
#include <gz/sim/components/JointVelocity.hh>
#include <gz/sim/components/JointVelocityCmd.hh>
#include <gz/sim/components/Link.hh>
#include <gz/sim/components/Model.hh>
#include <gz/sim/components/Name.hh>
#include <gz/sim/components/ParentEntity.hh>
#include <gz/sim/components/Physics.hh>
#include <gz/sim/components/PhysicsEnginePlugin.hh>
#include <gz/sim/components/Pose.hh>
#include <gz/sim/components/LinearVelocity.hh>
#include <gz/sim/components/AngularVelocity.hh>
#include <sdf/Physics.hh>
namespace rosm {
namespace sim=gz::sim; namespace c=sim::components;
Json::Value vec(const gz::math::Vector3d &v) { Json::Value a(Json::arrayValue);for(int i=0;i<3;++i)a.append(v[i]);return a; }
Json::Value pose(const gz::math::Pose3d &v) { Json::Value o;o["position_m"]=vec(v.Pos());o["quaternion_wxyz"]=Json::Value(Json::arrayValue);for(auto x:{v.Rot().W(),v.Rot().X(),v.Rot().Y(),v.Rot().Z()})o["quaternion_wxyz"].append(x);return o; }
template<class C> void enable(sim::EntityComponentManager &ecm,sim::Entity e) {if(!ecm.Component<C>(e))ecm.CreateComponent(e,C());}
template<class C> Json::Value joint(const sim::EntityComponentManager &ecm,sim::Entity e) { Json::Value o(Json::arrayValue);auto p=ecm.Component<C>(e);if(!p)return Json::nullValue;for(auto v:p->Data())o.append(v);return o; }
class WheeledObserver final:public sim::System, public sim::ISystemConfigure,public sim::ISystemConfigurePriority,public sim::ISystemPreUpdate,public sim::ISystemPostUpdate {
 sim::Entity world{},model{};std::map<std::string,sim::Entity> links,joints,collisions,observations,sensors;
 std::string scenario;gzFile output{};Json::StreamWriterBuilder writer;bool first{true};
 gz::transport::Node node;gz::transport::Node::Publisher command;double vx{},wz{};int64_t lastCommand{-1};Json::Value commands;
 ProcessingObservation processing;
 public:
 ~WheeledObserver() override{if(output)gzclose(output);}
 sim::System::PriorityType ConfigurePriority() override{return 100;}
 void Configure(const sim::Entity &e,const std::shared_ptr<const sdf::Element> &sdf,sim::EntityComponentManager &,sim::EventManager &) override {
  world=e;scenario=sdf->Get<std::string>("case");output=gzopen("/evidence/truth.jsonl.gz","wb6");if(!output)throw std::runtime_error("cannot open truth capture");writer["indentation"]="";writer["precision"]=17;command=node.Advertise<gz::msgs::Twist>("/cmd_vel");
 }
 void PreUpdate(const sim::UpdateInfo &info,sim::EntityComponentManager &ecm) override {
  if(!model){
   model=ecm.EntityByComponents(c::Model(),c::Name("robot"));if(!model)throw std::runtime_error("robot absent");
   ecm.Each<c::Link,c::Name,c::ParentEntity>([&](auto e,auto*,auto*n,auto*p){if(p->Data()==model)links[n->Data()]=e;return true;});
   ecm.Each<c::Joint,c::Name,c::ParentEntity>([&](auto e,auto*,auto*n,auto*p){if(p->Data()==model){joints[n->Data()]=e;enable<c::JointPosition>(ecm,e);enable<c::JointVelocity>(ecm,e);}return true;});
   for(auto &[name,e]:links){
    auto o=ecm.CreateEntity();ecm.CreateComponent(o,c::Name("truth_"+name));ecm.CreateComponent(o,c::ParentEntity(e));ecm.SetParentEntity(o,e);ecm.CreateComponent(o,c::Pose(gz::math::Pose3d::Zero));ecm.CreateComponent(o,c::WorldPose(sim::worldPose(e,ecm)));enable<c::WorldLinearVelocity>(ecm,o);enable<c::WorldAngularVelocity>(ecm,o);observations[name]=o;
    auto collision=ecm.EntityByComponents(c::Collision(),c::ParentEntity(e));collisions[name]=collision;enable<c::ContactSensorData>(ecm,collision);
   }
   for(auto name:{"planar","multi","imu"}){auto e=ecm.EntityByComponents(c::Name(name),c::ParentEntity(links.at("chassis")));auto o=ecm.CreateEntity();ecm.CreateComponent(o,c::Name(std::string("truth_")+name));ecm.CreateComponent(o,c::ParentEntity(links.at("chassis")));ecm.SetParentEntity(o,links.at("chassis"));ecm.CreateComponent(o,c::Pose(ecm.Component<c::Pose>(e)->Data()));ecm.CreateComponent(o,c::WorldPose(sim::worldPose(e,ecm)));sensors[name]=o;}
  }
  if(info.paused)return;
  for(auto &[name,e]:collisions)ecm.Component<c::ContactSensorData>(e)->Data().Clear();
  int64_t ns=std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count();
  // Repeat commands at20ms boundaries. Requested transition and actually consumed
  // wheel commands are both retained, so asynchronous dispatch is never truth.
  if(lastCommand<0||ns-lastCommand>=20000000){
   double t=ns*1e-9;vx=0;wz=0;if(scenario=="motion"){double cycle=std::fmod(t,20.);if(cycle<8)vx=.25;else if(cycle>=10&&cycle<16)wz=.5;}else if(t<12)vx=.25;
   gz::msgs::Twist m;m.mutable_linear()->set_x(vx);m.mutable_angular()->set_z(wz);command.Publish(m);lastCommand=ns;
  }
  commands=Json::Value();for(auto &[name,e]:joints)commands[name]=joint<c::JointVelocityCmd>(ecm,e);
 }
 void PostUpdate(const sim::UpdateInfo &info,const sim::EntityComponentManager &ecm) override {
  if(info.paused||!model)return;
  processing.Begin(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());
  if(first){
   Json::Value e;e["engine"]=ecm.Component<c::PhysicsEnginePlugin>(world)->Data();e["solver"]=ecm.Component<c::PhysicsSolver>(world)->Data();e["collision_detector"]=ecm.Component<c::PhysicsCollisionDetector>(world)->Data();auto p=ecm.Component<c::Physics>(world)->Data();e["step_s"]=p.MaxStepSize();e["real_time_factor"]=p.RealTimeFactor();e["max_contacts"]=p.MaxContacts();e["gravity_m_s2"]=vec(ecm.Component<c::Gravity>(world)->Data());
   e["contact_constraint"]["error_allowance_m"]=dart::constraint::ContactConstraint::getErrorAllowance();e["contact_constraint"]["error_reduction_parameter"]=dart::constraint::ContactConstraint::getErrorReductionParameter();e["contact_constraint"]["max_error_reduction_velocity_m_s"]=dart::constraint::ContactConstraint::getMaxErrorReductionVelocity();e["contact_constraint"]["constraint_force_mixing"]=dart::constraint::ContactConstraint::getConstraintForceMixing();
   for(auto &[name,id]:links){auto m=ecm.Component<c::Inertial>(id)->Data().MassMatrix();e["links"][name]["mass_kg"]=m.Mass();e["links"][name]["inertia_kg_m2"]=vec(m.DiagonalMoments());}
   std::ofstream("/evidence/effective.json")<<Json::writeString(writer,e)<<'\n';std::ifstream maps("/proc/self/maps");std::ofstream("/evidence/loaded-maps.txt")<<maps.rdbuf();first=false;
  }
  Json::Value row;row["iteration"]=Json::UInt64(info.iterations);row["sim_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());row["dt_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.dt).count());row["wall_monotonic_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count());row["clock_domain"]="Linux CLOCK_MONOTONIC";row["frame"]="world";row["units"]="m,s,rad,kg,N";
  for(auto &[name,e]:observations){row["links"][name]=pose(ecm.Component<c::WorldPose>(e)->Data());row["links"][name]["linear_velocity_m_s"]=vec(ecm.Component<c::WorldLinearVelocity>(e)->Data());row["links"][name]["angular_velocity_rad_s"]=vec(ecm.Component<c::WorldAngularVelocity>(e)->Data());}
  for(auto &[name,e]:sensors)row["sensors"][name]=pose(ecm.Component<c::WorldPose>(e)->Data());
  for(auto &[name,e]:joints){row["joints"][name]["position_rad"]=joint<c::JointPosition>(ecm,e);row["joints"][name]["velocity_rad_s"]=joint<c::JointVelocity>(ecm,e);row["joints"][name]["consumed_velocity_command_rad_s"]=commands[name];}
  row["command"]["last_published_sim_ns"]=Json::Int64(lastCommand);row["command"]["linear_m_s"]=vx;row["command"]["angular_rad_s"]=wz;
  row["contacts"]=Json::Value(Json::arrayValue);
  for(auto &[name,e]:collisions)for(const auto &ct:ecm.Component<c::ContactSensorData>(e)->Data().contact()){
   Json::Value c;c["link"]=name;c["collision1"]=ct.collision1().name();c["collision2"]=ct.collision2().name();c["points"]=Json::Value(Json::arrayValue);
   for(int i=0;i<ct.position_size();++i){Json::Value p;auto v=ct.position(i);p["position_m"]=vec({v.x(),v.y(),v.z()});if(i<ct.depth_size())p["depth_m"]=ct.depth(i);if(i<ct.normal_size()){auto n=ct.normal(i);p["normal_raw"]=vec({n.x(),n.y(),n.z()});}if(i<ct.wrench_size()){auto f=ct.wrench(i).body_1_wrench().force();p["force_N_raw"]=vec({f.x(),f.y(),f.z()});}c["points"].append(p);}row["contacts"].append(c);
  }
  auto line=Json::writeString(writer,row)+"\n";if(gzwrite(output,line.data(),line.size())!=int(line.size()))throw std::runtime_error("truth write failed");
  processing.End();
 }
};
}
GZ_ADD_PLUGIN(rosm::WheeledObserver,gz::sim::System,gz::sim::ISystemConfigure,gz::sim::ISystemConfigurePriority,gz::sim::ISystemPreUpdate,gz::sim::ISystemPostUpdate)
