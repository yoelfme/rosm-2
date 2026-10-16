// Disposable copied-frame proof. Rendering stays on this process's main thread.
#include <gz/rendering.hh>
#include <gz/rendering/OrbitViewController.hh>
#include <gz/transport/Node.hh>
#include <gz/msgs/pose_v.pb.h>
#include <gz/msgs/world_control.pb.h>
#include <gz/msgs/world_stats.pb.h>
#include <gz/msgs/boolean.pb.h>
#include <algorithm>
#include <chrono>
#include <cmath>
#include <csignal>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <mutex>
#include <sstream>
#include <string>
#include <thread>
#include <vector>
#include <fcntl.h>
#include <unistd.h>

namespace r = gz::rendering;
namespace m = gz::math;
using Clock = std::chrono::steady_clock;
volatile std::sig_atomic_t stopRequested = 0;
void stop(int) { stopRequested = 1; }
uint64_t ns() { return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch()).count(); }
double ms(Clock::time_point a, Clock::time_point b) { return std::chrono::duration<double,std::milli>(b-a).count(); }
void le(std::ostream &out, uint64_t value, unsigned bytes) { for(unsigned i=0;i<bytes;++i) out.put(static_cast<char>((value>>(i*8))&255)); }

struct PoseState {
  std::mutex mutex;
  std::map<std::string,m::Pose3d> latest;
  uint64_t messages=0;
  double simTime=0;
  bool paused=false, statsReceived=false;
  void stats(const gz::msgs::WorldStatistics &msg) {
    std::lock_guard<std::mutex> guard(mutex);
    simTime=msg.sim_time().sec()+msg.sim_time().nsec()*1e-9; paused=msg.paused(); statsReceived=true;
  }
  void receive(const gz::msgs::Pose_V &msg) {
    std::lock_guard<std::mutex> guard(mutex);
    ++messages;
    simTime=msg.header().stamp().sec()+msg.header().stamp().nsec()*1e-9;
    for(const auto &p:msg.pose()) if(p.name()=="falling" || p.name()=="pendulum")
      latest[p.name()]=m::Pose3d(m::Vector3d(p.position().x(),p.position().y(),p.position().z()),
        m::Quaterniond(p.orientation().w(),p.orientation().x(),p.orientation().y(),p.orientation().z()));
  }
};

r::VisualPtr box(const r::ScenePtr &scene,const std::string &name,
                const m::Vector3d &position,const m::Vector3d &size,const m::Color &color) {
  auto visual=scene->CreateVisual(name);
  visual->SetLocalPosition(position); visual->SetLocalScale(size);
  visual->AddGeometry(scene->CreateBox());
  auto material=scene->CreateMaterial(name+"_material");
  material->SetAmbient(color); material->SetDiffuse(color); material->SetEmissive(color);
  material->SetSpecular(0,0,0); material->SetCastShadows(false);
  visual->SetMaterial(material); scene->RootVisual()->AddChild(visual);
  return visual;
}

int main(int argc,char **argv) {
  if(argc<2) { std::cerr<<"usage: owned-camera FRAME_PATH [WATCHDOG_SECONDS<=600]\n"; return 2; }
  const std::filesystem::path framePath=std::filesystem::absolute(argv[1]);
  std::filesystem::create_directories(framePath.parent_path());
  const double maxSeconds=argc>2?std::clamp(std::stod(argv[2]),1.0,600.0):60.0;
  std::signal(SIGINT,stop); std::signal(SIGTERM,stop);
  std::cout<<std::unitbuf;
  gz::common::Console::SetVerbosity(2);
  auto *engine=r::engine("ogre2",{{"metal","1"}});
  if(!engine || engine->GraphicsAPI()!=r::GraphicsAPI::METAL) {
    std::cerr<<"Expected real Ogre2 Metal engine\n"; return 3;
  }
  // Destroy all camera/controller/visual owners before unloading their engine.
  struct EngineLifetime { ~EngineLifetime() { r::unloadEngine("ogre2"); } } engineLifetime;
  auto scene=engine->CreateScene("rosm_owned_visualization");
  scene->SetAmbientLight(0.9,0.9,0.9); scene->SetBackgroundColor(0.045,0.065,0.09);
  auto ground=box(scene,"ground",{0,0,-0.05},{12,12,0.1},{0.20,0.23,0.28,1});
  auto red=box(scene,"red_reference",{3,1.5,1},{0.5,1,2},{1,0,0,1});
  auto blue=box(scene,"blue_reference",{3,-1.5,1},{0.5,1,2},{0,0,1,1});
  auto falling=box(scene,"falling",{-2,2,2},{0.4,0.4,0.4},{0.95,0.65,0.15,1});
  auto pendulum=scene->CreateVisual("pendulum");
  pendulum->SetLocalPose(m::Pose3d(-2,-2,2,0,0.6,0));
  scene->RootVisual()->AddChild(pendulum);
  auto rod=box(scene,"pendulum_rod",{0,0,-0.5},{0.1,0.1,1},{0.1,0.85,0.55,1});
  scene->RootVisual()->RemoveChild(rod); pendulum->AddChild(rod);
  auto anchor=box(scene,"pendulum_anchor",{-2,-2,2},{0.2,0.2,0.2},{0.8,0.8,0.8,1});
  auto light=scene->CreateDirectionalLight(); light->SetDirection(-1,0,-1); light->SetDiffuseColor(0.7,0.7,0.7);
  scene->RootVisual()->AddChild(light);
  auto camera=scene->CreateCamera("owned_inspection_camera");
  unsigned width=800,height=500;
  camera->SetImageWidth(width); camera->SetImageHeight(height); camera->SetImageFormat(r::PF_R8G8B8);
  camera->SetAspectRatio(double(width)/height); camera->SetHFOV(1.0); camera->SetNearClipPlane(0.1); camera->SetFarClipPlane(100);
  camera->SetAntiAliasing(2); camera->SetLocalPosition(-7,-9,7); camera->SetLocalRotation(0,0.505,0.910);
  scene->RootVisual()->AddChild(camera);
  r::OrbitViewController controller(camera); controller.SetTarget({0,0,0.7});
  auto ray=scene->CreateRayQuery(); ray->SetPreferGpu(true);
  auto image=camera->CreateImage();
  std::vector<unsigned char> bgra(width*height*4);
  gz::transport::Node node;
  PoseState poses;
  if(!node.Subscribe("/world/native_probe/dynamic_pose/info",&PoseState::receive,&poses)) return 4;
  if(!node.Subscribe("/world/native_probe/stats",&PoseState::stats,&poses)) return 4;
  std::cout<<"ROSM_META {\"engine\":\"ogre2\",\"graphics_api\":\"metal\",\"camera\":\"owned_inspection_camera\",\"robot_sensor\":false,\"pixel_format\":\"BGRA8\",\"max_pending_frames\":1,\"watchdog_seconds\":"<<maxSeconds<<",\"pid\":"<<getpid()<<",\"frame_path\":\""<<framePath.string()<<"\"}"<<std::endl;
  int flags=fcntl(STDIN_FILENO,F_GETFL,0); fcntl(STDIN_FILENO,F_SETFL,flags|O_NONBLOCK);
  std::string input;
  uint64_t seq=0;
  auto started=Clock::now();
  std::ofstream timings(framePath.string()+".timings.csv");
  timings<<"sequence,width,height,capture_ms,convert_write_ms,pose_messages,simulation_seconds\n";
  while(!stopRequested && std::chrono::duration<double>(Clock::now()-started).count()<maxSeconds) {
    auto frameStarted=Clock::now();
    char buf[1024]; ssize_t n;
    while((n=read(STDIN_FILENO,buf,sizeof(buf)))>0) { input.append(buf,n); if(input.size()>8192) { std::cerr<<"Command input bound exceeded\n"; stopRequested=1; break; } }
    size_t end;
    while((end=input.find('\n'))!=std::string::npos) {
      std::string command=input.substr(0,end); input.erase(0,end+1);
      std::istringstream in(command); std::string op; double x=0,y=0; in>>op;
      if(op=="quit") { stopRequested=1; break; }
      if(op=="pause" || op=="resume") {
        gz::msgs::WorldControl request; request.set_pause(op=="pause");
        gz::msgs::Boolean response; bool serviceResult=false;
        bool executed=node.Request("/world/native_probe/control",request,500,response,serviceResult);
        std::cout<<"ROSM_CONTROL {\"op\":\""<<op<<"\",\"executed\":"<<(executed?"true":"false")<<",\"accepted\":"<<(serviceResult && response.data()?"true":"false")<<"}"<<std::endl;
      }
      else if(op=="reset") { camera->SetLocalPosition(-7,-9,7); camera->SetLocalRotation(0,0.505,0.910); controller.SetTarget({0,0,0.7}); }
      else if(op=="orbit" && in>>x>>y) controller.Orbit({std::clamp(x,-200.0,200.0),std::clamp(y,-200.0,200.0)});
      else if(op=="pan" && in>>x>>y) controller.Pan({std::clamp(x,-200.0,200.0),std::clamp(y,-200.0,200.0)});
      else if(op=="zoom" && in>>x) controller.Zoom(std::clamp(x,-5.0,5.0));
      else if(op=="resize" && in>>x>>y) {
        width=static_cast<unsigned>(std::clamp(x,160.0,1600.0)); height=static_cast<unsigned>(std::clamp(y,120.0,1000.0));
        camera->SetImageWidth(width); camera->SetImageHeight(height); camera->SetAspectRatio(double(width)/height);
        image=camera->CreateImage(); bgra.resize(width*height*4);
      } else if(op=="pick" && in>>x>>y) {
        ray->SetFromCamera(camera,{2*std::clamp(x,0.0,1.0)-1,1-2*std::clamp(y,0.0,1.0)});
        auto hit=ray->ClosestPoint(); auto visual=scene->VisualById(hit.objectId);
        std::cout<<"ROSM_PICK {\"hit\":"<<(hit?"true":"false")<<",\"entity\":\""<<(visual?visual->Name():"")<<"\",\"id\":"<<hit.objectId<<",\"distance\":"<<hit.distance<<",\"gpu\":"<<(ray->UsesGpu()?"true":"false")<<"}"<<std::endl;
      } else { std::cout<<"ROSM_ERROR {\"reason\":\"unknown_or_invalid_command\"}"<<std::endl; continue; }
      auto p=camera->WorldPose();
      std::cout<<"ROSM_COMMAND {\"op\":\""<<op<<"\",\"width\":"<<width<<",\"height\":"<<height<<",\"camera_position\":["<<p.Pos().X()<<','<<p.Pos().Y()<<','<<p.Pos().Z()<<"]}"<<std::endl;
    }
    if(stopRequested) break;
    uint64_t poseMessages=0; double simulationSeconds=0; bool paused=false, statsReceived=false;
    {
      std::lock_guard<std::mutex> guard(poses.mutex);
      poseMessages=poses.messages; simulationSeconds=poses.simTime; paused=poses.paused; statsReceived=poses.statsReceived;
      if(poses.latest.count("falling")) falling->SetWorldPose(poses.latest.at("falling"));
      if(poses.latest.count("pendulum")) pendulum->SetWorldPose(poses.latest.at("pendulum"));
    }
    auto captureStarted=Clock::now(); camera->Capture(image); auto captureEnded=Clock::now();
    const auto *rgb=image.Data<unsigned char>();
    for(size_t p=0;p<size_t(width)*height;++p) { bgra[4*p]=rgb[3*p+2]; bgra[4*p+1]=rgb[3*p+1]; bgra[4*p+2]=rgb[3*p]; bgra[4*p+3]=255; }
    std::string temporary=framePath.string()+".tmp";
    { std::ofstream frame(temporary,std::ios::binary|std::ios::trunc); frame.write("ROSMFRM1",8); le(frame,++seq,8); le(frame,width,4); le(frame,height,4); le(frame,ns(),8); frame.write(reinterpret_cast<char*>(bgra.data()),bgra.size()); if(!frame) { std::cerr<<"Frame write failed\n"; return 5; } }
    std::filesystem::rename(temporary,framePath);
    auto writeEnded=Clock::now();
    timings<<seq<<','<<width<<','<<height<<','<<ms(captureStarted,captureEnded)<<','<<ms(captureEnded,writeEnded)<<','<<poseMessages<<','<<simulationSeconds<<'\n';
    if(seq==1 || seq%15==0) {
      std::cout<<"ROSM_STATE {\"received\":"<<(statsReceived?"true":"false")<<",\"paused\":"<<(paused?"true":"false")<<",\"simulation_seconds\":"<<simulationSeconds<<",\"pose_messages\":"<<poseMessages<<",\"falling_z\":"<<falling->WorldPosition().Z()<<",\"pendulum_pitch\":"<<pendulum->WorldRotation().Pitch()<<"}"<<std::endl;
      auto rp=camera->Project(red->WorldPosition()); auto bp=camera->Project(blue->WorldPosition());
      std::cout<<"ROSM_FRAME {\"seq\":"<<seq<<",\"width\":"<<width<<",\"height\":"<<height<<",\"capture_ms\":"<<ms(captureStarted,captureEnded)<<",\"convert_write_ms\":"<<ms(captureEnded,writeEnded)<<",\"pose_messages\":"<<poseMessages<<",\"simulation_seconds\":"<<simulationSeconds<<",\"falling_z\":"<<falling->WorldPosition().Z()<<",\"red_pixel\":["<<rp.X()<<','<<rp.Y()<<"],\"blue_pixel\":["<<bp.X()<<','<<bp.Y()<<"]}"<<std::endl;
    }
    std::this_thread::sleep_until(frameStarted+std::chrono::milliseconds(66));
  }
  node.Unsubscribe("/world/native_probe/dynamic_pose/info");
  node.Unsubscribe("/world/native_probe/stats");
  timings.flush();
  std::cout<<"ROSM_STOP {\"frames\":"<<seq<<",\"reason\":\""<<(stopRequested?"requested":"watchdog")<<"\"}"<<std::endl;
  ray.reset(); camera.reset(); scene.reset();
  return 0;
}
