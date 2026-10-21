// Independent upstream reference instrumentation. Controllers remain real native plugins.
#include <chrono>
#include <fstream>
#include <map>
#include <stdexcept>
#include <time.h>
#include <json/json.h>
#include <zlib.h>
#include <dart/constraint/ContactConstraint.hpp>
#include <gz/plugin/Register.hh>
#include <gz/transport/Node.hh>
#include <gz/msgs/double.pb.h>
#include <gz/sim/System.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/Collision.hh>
#include <gz/sim/components/ContactSensorData.hh>
#include <gz/sim/components/Gravity.hh>
#include <gz/sim/components/Inertial.hh>
#include <gz/sim/components/Joint.hh>
#include <gz/sim/components/JointAxis.hh>
#include <gz/sim/components/JointPosition.hh>
#include <gz/sim/components/JointPositionReset.hh>
#include <gz/sim/components/JointVelocity.hh>
#include <gz/sim/components/JointForceCmd.hh>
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
namespace sim=gz::sim;namespace c=sim::components;
int64_t cpu(clockid_t clock){timespec t{};if(clock_gettime(clock,&t))throw std::runtime_error("CPU clock unavailable");return int64_t(t.tv_sec)*1000000000+t.tv_nsec;}
Json::Value vec(const gz::math::Vector3d &v){Json::Value a(Json::arrayValue);for(int i=0;i<3;++i)a.append(v[i]);return a;}
Json::Value pose(const gz::math::Pose3d &v){Json::Value a;a["position_m"]=vec(v.Pos());a["quaternion_wxyz"]=Json::Value(Json::arrayValue);for(auto x:{v.Rot().W(),v.Rot().X(),v.Rot().Y(),v.Rot().Z()})a["quaternion_wxyz"].append(x);return a;}
template<class C>void enable(sim::EntityComponentManager &ecm,sim::Entity e){if(!ecm.Component<C>(e))ecm.CreateComponent(e,C());}
template<class C>Json::Value joint(const sim::EntityComponentManager &ecm,sim::Entity e){Json::Value a(Json::arrayValue);auto p=ecm.Component<C>(e);if(!p)return Json::nullValue;for(auto v:p->Data())a.append(v);return a;}
class MechanismObserver final:public sim::System,public sim::ISystemConfigure,public sim::ISystemConfigurePriority,public sim::ISystemPreUpdate,public sim::ISystemPostUpdate{
 sim::Entity world{};bool discovered{},first{true};std::string scenario;std::map<std::string,sim::Entity> links,joints,collisions,observations;
 std::map<std::string,gz::transport::Node::Publisher> publishers;gz::transport::Node node;gzFile output{};Json::StreamWriterBuilder writer;Json::Value force,velocity;int64_t lastPublish{-1},observerCpu{},samples{};double direction{};
 public:
 ~MechanismObserver() override{if(output)gzclose(output);Json::Value r;r["postupdate_callback_cpu_ns"]=Json::Int64(observerCpu);r["samples"]=Json::Int64(samples);r["clock"]="Linux CLOCK_THREAD_CPUTIME_ID, callback construction+serialization+gzip write, excluding final gzip close";std::ofstream("/evidence/observer-cost.json")<<Json::writeString(writer,r)<<'\n';}
 sim::System::PriorityType ConfigurePriority() override{return 100;}
 void Configure(const sim::Entity&e,const std::shared_ptr<const sdf::Element>&sdf,sim::EntityComponentManager&,sim::EventManager&)override{
  world=e;scenario=sdf->Get<std::string>("case");output=gzopen("/evidence/truth.jsonl.gz","wb6");if(!output)throw std::runtime_error("output unavailable");writer["indentation"]="";writer["precision"]=17;
  if(scenario!="pendulum"&&scenario!="freefall")for(auto name:{"joint1","joint2","slide"})publishers[name]=node.Advertise<gz::msgs::Double>(std::string("/command/")+name);
 }
 void PreUpdate(const sim::UpdateInfo&info,sim::EntityComponentManager&ecm)override{
  if(!discovered){
   for(auto modelName:{"mechanism","cube"}){auto m=ecm.EntityByComponents(c::Model(),c::Name(modelName));if(!m)continue;
    ecm.Each<c::Link,c::Name,c::ParentEntity>([&](auto e,auto*,auto*n,auto*p){if(p->Data()==m)links[std::string(modelName)+"/"+n->Data()]=e;return true;});
    if(std::string(modelName)=="mechanism")ecm.Each<c::Joint,c::Name,c::ParentEntity>([&](auto e,auto*,auto*n,auto*p){if(p->Data()==m&&n->Data()!="world_mount"){joints[n->Data()]=e;enable<c::JointPosition>(ecm,e);enable<c::JointVelocity>(ecm,e);}return true;});
   }
   for(auto &[name,e]:links){auto o=ecm.CreateEntity();ecm.CreateComponent(o,c::Name("truth_"+name));ecm.CreateComponent(o,c::ParentEntity(e));ecm.SetParentEntity(o,e);ecm.CreateComponent(o,c::Pose(gz::math::Pose3d::Zero));ecm.CreateComponent(o,c::WorldPose(sim::worldPose(e,ecm)));enable<c::WorldLinearVelocity>(ecm,o);enable<c::WorldAngularVelocity>(ecm,o);observations[name]=o;auto collision=ecm.EntityByComponents(c::Collision(),c::ParentEntity(e));collisions[name]=collision;enable<c::ContactSensorData>(ecm,collision);}
   if(scenario=="pendulum")ecm.CreateComponent(joints.at("joint2"),c::JointPositionReset({.3}));
   if(scenario=="limits"){ecm.CreateComponent(joints.at("joint1"),c::JointPositionReset({-1.56}));ecm.CreateComponent(joints.at("joint2"),c::JointPositionReset({-1.56}));ecm.CreateComponent(joints.at("slide"),c::JointPositionReset({.001}));}
   discovered=true;
  }
  if(info.paused)return;
  for(auto &[name,e]:collisions)ecm.Component<c::ContactSensorData>(e)->Data().Clear();
  int64_t ns=std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count();double t=ns*1e-9;
  if(!publishers.empty()&&(lastPublish<0||ns-lastPublish>=20000000)){
   direction=scenario=="motion"?(int(t/5)%2?-1:1):scenario=="stop"?(t<5?1:0):(t<5?-1:1);
   for(auto &[name,pub]:publishers){gz::msgs::Double msg;msg.set_data(direction*(name=="slide"?.05:.5));pub.Publish(msg);}lastPublish=ns;
  }
  force=Json::Value();velocity=Json::Value();for(auto &[name,e]:joints){force[name]=joint<c::JointForceCmd>(ecm,e);velocity[name]=joint<c::JointVelocityCmd>(ecm,e);}
 }
 void PostUpdate(const sim::UpdateInfo&info,const sim::EntityComponentManager&ecm)override{
  if(info.paused||!discovered)return;
  auto started=cpu(CLOCK_THREAD_CPUTIME_ID);
  if(first){Json::Value e;e["engine"]=ecm.Component<c::PhysicsEnginePlugin>(world)->Data();e["solver"]=ecm.Component<c::PhysicsSolver>(world)->Data();e["collision_detector"]=ecm.Component<c::PhysicsCollisionDetector>(world)->Data();auto p=ecm.Component<c::Physics>(world)->Data();e["step_s"]=p.MaxStepSize();e["real_time_factor"]=p.RealTimeFactor();e["max_contacts"]=p.MaxContacts();e["gravity_m_s2"]=vec(ecm.Component<c::Gravity>(world)->Data());
   e["contact_constraint"]["error_allowance_m"]=dart::constraint::ContactConstraint::getErrorAllowance();e["contact_constraint"]["error_reduction_parameter"]=dart::constraint::ContactConstraint::getErrorReductionParameter();e["contact_constraint"]["max_error_reduction_velocity_m_s"]=dart::constraint::ContactConstraint::getMaxErrorReductionVelocity();e["contact_constraint"]["constraint_force_mixing"]=dart::constraint::ContactConstraint::getConstraintForceMixing();
   for(auto &[name,id]:links){auto m=ecm.Component<c::Inertial>(id)->Data().MassMatrix();e["links"][name]["mass_kg"]=m.Mass();e["links"][name]["inertia_kg_m2"]=vec(m.DiagonalMoments());}
   for(auto &[name,id]:joints){auto a=ecm.Component<c::JointAxis>(id)->Data();e["joints"][name]["axis"]=vec(a.Xyz());e["joints"][name]["lower"]=a.Lower();e["joints"][name]["upper"]=a.Upper();e["joints"][name]["effort"]=a.Effort();e["joints"][name]["damping"]=a.Damping();e["joints"][name]["friction"]=a.Friction();}
   std::ofstream("/evidence/effective.json")<<Json::writeString(writer,e)<<'\n';std::ifstream maps("/proc/self/maps");std::ofstream("/evidence/loaded-maps.txt")<<maps.rdbuf();first=false;
  }
  Json::Value row;row["iteration"]=Json::UInt64(info.iterations);row["sim_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());row["dt_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.dt).count());row["wall_monotonic_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count());row["engine_process_cpu_ns"]=Json::Int64(cpu(CLOCK_PROCESS_CPUTIME_ID));row["frame"]="world";row["units"]="m,s,rad,kg,N,Nm";
  for(auto &[name,e]:observations){row["links"][name]=pose(ecm.Component<c::WorldPose>(e)->Data());row["links"][name]["linear_velocity_m_s"]=vec(ecm.Component<c::WorldLinearVelocity>(e)->Data());row["links"][name]["angular_velocity_rad_s"]=vec(ecm.Component<c::WorldAngularVelocity>(e)->Data());}
  for(auto &[name,e]:joints){row["joints"][name]["position"]=joint<c::JointPosition>(ecm,e);row["joints"][name]["velocity"]=joint<c::JointVelocity>(ecm,e);row["joints"][name]["force_command"]=force[name];row["joints"][name]["kinematic_velocity_command"]=velocity[name];row["joints"][name]["units"]=name=="slide"?"m,m/s,N":"rad,rad/s,Nm";}
  row["command"]["last_published_sim_ns"]=Json::Int64(lastPublish);row["command"]["direction"]=direction;row["command"]["actuation_enabled"]=!publishers.empty();row["contacts"]=Json::Value(Json::arrayValue);
  for(auto &[name,e]:collisions)for(const auto &ct:ecm.Component<c::ContactSensorData>(e)->Data().contact()){Json::Value c;c["link"]=name;c["collision1"]=ct.collision1().name();c["collision2"]=ct.collision2().name();c["points"]=Json::Value(Json::arrayValue);for(int i=0;i<ct.position_size();++i){Json::Value p;auto v=ct.position(i);p["position_m"]=vec({v.x(),v.y(),v.z()});if(i<ct.depth_size())p["depth_m"]=ct.depth(i);if(i<ct.normal_size()){auto n=ct.normal(i);p["normal_raw"]=vec({n.x(),n.y(),n.z()});}if(i<ct.wrench_size()){auto f=ct.wrench(i).body_1_wrench().force();p["force_N_raw"]=vec({f.x(),f.y(),f.z()});}c["points"].append(p);}row["contacts"].append(c);}
  auto line=Json::writeString(writer,row)+"\n";if(gzwrite(output,line.data(),line.size())!=int(line.size()))throw std::runtime_error("truth write failed");observerCpu+=cpu(CLOCK_THREAD_CPUTIME_ID)-started;++samples;
 }
};
}
GZ_ADD_PLUGIN(rosm::MechanismObserver,gz::sim::System,gz::sim::ISystemConfigure,gz::sim::ISystemConfigurePriority,gz::sim::ISystemPreUpdate,gz::sim::ISystemPostUpdate)
