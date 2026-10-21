#include "render_readback.hh"
// Read-only native ECS snapshots. Creation/removal is done by upstream UserCommands.
#include <chrono>
#include <cmath>
#include <cstdlib>
#include <cstdio>
#include <fstream>
#include <set>
#include <json/json.h>
#include <zlib.h>
#include <dart/constraint/ContactConstraint.hpp>
#include <gz/plugin/Register.hh>
#include <gz/sim/System.hh>
#include <gz/sim/Util.hh>
#include <gz/sim/components/Name.hh>
#include <gz/sim/components/ParentEntity.hh>
#include <gz/sim/components/Pose.hh>
#include <gz/sim/components/Model.hh>
#include <gz/sim/components/Link.hh>
#include <gz/sim/components/Visual.hh>
#include <gz/sim/components/Collision.hh>
#include <gz/sim/components/Joint.hh>
#include <gz/sim/components/JointType.hh>
#include <gz/sim/components/JointAxis.hh>
#include <gz/sim/components/Geometry.hh>
#include <gz/sim/components/Physics.hh>
#include <gz/sim/components/PhysicsEnginePlugin.hh>
#include <sdf/Geometry.hh>
#include <sdf/Mesh.hh>
namespace rosm {
namespace sim=gz::sim;namespace c=sim::components;
Json::Value vec(const gz::math::Vector3d &v){Json::Value a(Json::arrayValue);for(int i=0;i<3;++i)a.append(v[i]);return a;}
Json::Value bound(double value){if(std::isfinite(value))return value;Json::Value o;o["kind"]=std::isinf(value)?(value<0?"negative-infinity":"positive-infinity"):"NaN";return o;}
class ResourceObserver final:public sim::System,public sim::ISystemConfigure,public sim::ISystemPostUpdate{
 sim::Entity world{};std::string folder;gzFile stream{};Json::StreamWriterBuilder writer;std::set<sim::Entity> previous;uint64_t lastIteration=~uint64_t(0);
 RenderReadback render;
 public:
 ~ResourceObserver()override{if(stream)gzclose(stream);}
 void Configure(const sim::Entity&e,const std::shared_ptr<const sdf::Element>&,sim::EntityComponentManager&,sim::EventManager&events)override{render.Configure(events);world=e;folder=std::getenv("ROSM_RESOURCE_OUTPUT");stream=gzopen((folder+"/states.jsonl.gz").c_str(),"wb6");writer["indentation"]="";writer["precision"]=17;}
 void PostUpdate(const sim::UpdateInfo &info,const sim::EntityComponentManager&ecm)override{
  std::set<sim::Entity> ids;ecm.Each<c::Name>([&](auto e,auto*){ids.insert(e);return true;});
  if(ids==previous&&(info.iterations==lastIteration||info.iterations%50))return;
  previous=ids;lastIteration=info.iterations;
  Json::Value row;row["iteration"]=Json::UInt64(info.iterations);row["paused"]=info.paused;row["sim_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(info.simTime).count());row["wall_monotonic_ns"]=Json::Int64(std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count());row["entities"]=Json::Value(Json::arrayValue);
  ecm.Each<c::Name>([&](auto e,auto*n){Json::Value o;o["id"]=Json::UInt64(e);o["name"]=n->Data();o["scoped_name"]=sim::scopedName(e,ecm,"::",false);auto parent=ecm.Component<c::ParentEntity>(e);if(parent)o["parent"]=Json::UInt64(parent->Data());
   o["kind"]=ecm.Component<c::Model>(e)?"model":ecm.Component<c::Link>(e)?"link":ecm.Component<c::Visual>(e)?"visual":ecm.Component<c::Collision>(e)?"collision":ecm.Component<c::Joint>(e)?"joint":"other";
   if(ecm.Component<c::Pose>(e)){auto p=sim::worldPose(e,ecm);o["world_position_m"]=vec(p.Pos());o["world_quaternion_wxyz"]=Json::Value(Json::arrayValue);for(auto q:{p.Rot().W(),p.Rot().X(),p.Rot().Y(),p.Rot().Z()})o["world_quaternion_wxyz"].append(q);}
   if(auto t=ecm.Component<c::JointType>(e))o["joint_type_enum"]=int(t->Data());
   if(auto a=ecm.Component<c::JointAxis>(e)){o["joint_axis"]=vec(a->Data().Xyz());o["joint_lower"]=bound(a->Data().Lower());o["joint_upper"]=bound(a->Data().Upper());}
   if(auto g=ecm.Component<c::Geometry>(e)){o["geometry_type_enum"]=int(g->Data().Type());if(auto m=g->Data().MeshShape()){o["mesh_uri"]=m->Uri();o["mesh_scale"]=vec(m->Scale());}}
   row["entities"].append(o);return true;
  });
  auto physics=ecm.Component<c::Physics>(world);if(physics){row["physics"]["step_s"]=physics->Data().MaxStepSize();row["physics"]["requested_rtf"]=physics->Data().RealTimeFactor();row["physics"]["max_contacts"]=physics->Data().MaxContacts();}
  if(auto p=ecm.Component<c::PhysicsEnginePlugin>(world))row["physics"]["engine"]=p->Data();
  if(auto p=ecm.Component<c::PhysicsSolver>(world))row["physics"]["solver"]=p->Data();
  if(auto p=ecm.Component<c::PhysicsCollisionDetector>(world))row["physics"]["collision_detector"]=p->Data();
  row["dart_contact_defaults"]["error_allowance_m"]=dart::constraint::ContactConstraint::getErrorAllowance();
  row["dart_contact_defaults"]["error_reduction_parameter"]=dart::constraint::ContactConstraint::getErrorReductionParameter();
  row["dart_contact_defaults"]["max_error_reduction_velocity_m_s"]=dart::constraint::ContactConstraint::getMaxErrorReductionVelocity();
  row["dart_contact_defaults"]["constraint_force_mixing"]=dart::constraint::ContactConstraint::getConstraintForceMixing();
  std::string data=Json::writeString(writer,row)+"\n";gzwrite(stream,data.data(),data.size());gzflush(stream,Z_SYNC_FLUSH);{std::ofstream file(folder+"/state.tmp");file<<data;}std::rename((folder+"/state.tmp").c_str(),(folder+"/current-state.json").c_str());std::ifstream maps("/proc/self/maps");std::ofstream(folder+"/loaded-maps.txt")<<maps.rdbuf();
 }
};
}
GZ_ADD_PLUGIN(rosm::ResourceObserver,gz::sim::System,gz::sim::ISystemConfigure,gz::sim::ISystemPostUpdate)
