// Bounded processing observations; never an uninstrumented performance estimate.
#pragma once
#include <chrono>
#include <fstream>
#include <stdexcept>
#include <time.h>
#include <json/json.h>
namespace rosm {
inline int64_t CpuNow(clockid_t clock) {timespec t{};if(clock_gettime(clock,&t))throw std::runtime_error("CPU clock unavailable");return int64_t(t.tv_sec)*1000000000+t.tv_nsec;}
class ProcessingObservation {
 Json::Value data;int64_t start{},total{},count{};
 public:
 void Begin(int64_t sim) {
  start=CpuNow(CLOCK_THREAD_CPUTIME_ID);auto engine=CpuNow(CLOCK_PROCESS_CPUTIME_ID);
  auto wall=std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
  if(!count){data["engine_start_cpu_ns"]=Json::Int64(engine);data["first_sim_ns"]=Json::Int64(sim);data["first_wall_ns"]=Json::Int64(wall);}
  data["engine_end_cpu_ns"]=Json::Int64(engine);data["last_sim_ns"]=Json::Int64(sim);data["last_wall_ns"]=Json::Int64(wall);
 }
 void End(){total+=CpuNow(CLOCK_THREAD_CPUTIME_ID)-start;++count;}
 ~ProcessingObservation(){data["samples"]=Json::Int64(count);data["postupdate_callback_cpu_ns"]=Json::Int64(total);data["clock"]="Linux CLOCK_PROCESS_CPUTIME_ID between first/last active PostUpdate starts; CLOCK_THREAD_CPUTIME_ID callback body including serialization, excluding final gzip close; callback sum includes the final callback while engine delta ends at its start, so these are different overlapping windows";data["scope"]="instrumented observations, nested in engine process CPU; no exclusive attribution or overhead estimate";Json::StreamWriterBuilder writer;std::ofstream("/evidence/observer-cost.json")<<Json::writeString(writer,data)<<'\n';}
};
}
