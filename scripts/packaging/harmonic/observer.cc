#include <gz/transport/Node.hh>
#include <gz/msgs/clock.pb.h>
#include <gz/msgs/image.pb.h>
#include <gz/msgs/pose_v.pb.h>
#include <atomic>
#include <chrono>
#include <cmath>
#include <csignal>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <set>
#include <thread>
namespace {
volatile std::sig_atomic_t stop = 0;
std::mutex mutex;
std::ofstream samples;
std::filesystem::path out;
std::set<std::string> saved;
void signalHandler(int) { stop = 1; }
double stamp(const gz::msgs::Header &h) { return h.stamp().sec() + h.stamp().nsec()*1e-9; }
template<class T> void raw(const std::string &name, const T &message) {
 if (saved.insert(name).second) {
  std::ofstream data(out/(name+".pb"),std::ios::binary); if (!message.SerializeToOstream(&data)) { std::cerr << "raw capture failed\n"; stop = 1; }
  std::ofstream text(out/(name+".txt")); text << message.DebugString();
 }
}
void clockSample(const gz::msgs::Clock &m) { std::lock_guard<std::mutex> lock(mutex); raw("clock",m); samples << "clock," << m.sim().sec()+m.sim().nsec()*1e-9 << '\n'; }
void pose(const gz::msgs::Pose_V &m) { std::lock_guard<std::mutex> lock(mutex); for (const auto &p:m.pose()) if(p.name()=="falling") samples << "pose," << stamp(m.header()) << ',' << p.position().z() << '\n'; }
void rgb(const gz::msgs::Image &m) {
 std::lock_guard<std::mutex> lock(mutex);
 bool valid=m.width()==640 && m.height()==480 && m.step()>=1920 && m.data().size()>=static_cast<size_t>(m.step())*m.height() && m.pixel_format_type()==gz::msgs::RGB_INT8;
 unsigned low=0, high=0, other=0;
 if(valid) for(unsigned y=180;y<300;y++) for(unsigned x=240;x<400;x++) {
  auto i=y*m.step()+x*3; auto r=static_cast<unsigned char>(m.data()[i]); auto g=static_cast<unsigned char>(m.data()[i+1]); auto b=static_cast<unsigned char>(m.data()[i+2]);
  if(r>g*3 && r>b*3 && r>40) {if(r<180) low++; else high++;} else other++;
 }
 samples << "rgb," << stamp(m.header()) << ',' << m.width() << ',' << m.height() << ',' << m.data().size() << ',' << valid << ',' << low << ',' << high << ',' << other << '\n';
 if(valid && !saved.count("rgb")) { std::ofstream image(out/"rgb.ppm",std::ios::binary); image<<"P6\n640 480\n255\n"; for(unsigned y=0;y<480;y++) image.write(m.data().data()+y*m.step(),1920); }
 raw("rgb",m);
}
void depth(const gz::msgs::Image &m) {
 std::lock_guard<std::mutex> lock(mutex);
 bool valid=m.width()==640 && m.height()==480 && m.step()>=2560 && m.data().size()>=static_cast<size_t>(m.step())*m.height() && m.pixel_format_type()==gz::msgs::R_FLOAT32;
 float center=NAN; if(valid)std::memcpy(&center,m.data().data()+240*m.step()+320*sizeof(float),sizeof(float));
 samples << "depth," << stamp(m.header()) << ',' << m.width() << ',' << m.height() << ',' << m.data().size() << ',' << valid << ',' << center << '\n'; raw("depth",m);
}
}
int main(int argc,char **argv) {
 if(argc!=2)return 2; out=argv[1]; std::filesystem::create_directories(out); samples.open(out/"samples.csv");samples<<std::setprecision(12); if(!samples)return 3;
 std::signal(SIGINT,signalHandler);std::signal(SIGTERM,signalHandler);
 gz::transport::Node node;
 if(!node.Subscribe("/world/relocation_probe/clock",clockSample) || !node.Subscribe("/world/relocation_probe/dynamic_pose/info",pose) || !node.Subscribe("/relocation/rgb",rgb) || !node.Subscribe("/relocation/depth",depth)) return 4;
 std::cout<<"READY\n"<<std::flush;
 auto deadline=std::chrono::steady_clock::now()+std::chrono::seconds(90);
 while(!stop && std::chrono::steady_clock::now()<deadline)std::this_thread::sleep_for(std::chrono::milliseconds(50));
 node.Unsubscribe("/world/relocation_probe/clock");node.Unsubscribe("/world/relocation_probe/dynamic_pose/info");node.Unsubscribe("/relocation/rgb");node.Unsubscribe("/relocation/depth");samples.flush();return stop?0:5;
}
