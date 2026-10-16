#pragma once
#include <map>
#include <string>
#include <fstream>
#include <memory>
#include <set>
#include <sdf/Root.hh>
#include <sdf/World.hh>
#include <sdf/Model.hh>
#include <sdf/Link.hh>
#include <sdf/Sensor.hh>
#include <sdf/Camera.hh>
#include <gz/plugin/Register.hh>
#include <gz/sim/System.hh>
#include <gz/sim/EventManager.hh>
#include <gz/sim/rendering/Events.hh>
#include <gz/rendering/RenderingIface.hh>
#include <gz/rendering/RenderEngine.hh>
#include <gz/rendering/Scene.hh>
#include <gz/rendering/Camera.hh>
#include <gz/rendering/ogre2/Ogre2RenderEngine.hh>
#include <OgreRoot.h>
#include <OgreCamera.h>
#include <OgreViewport.h>
#include <gz/rendering/ogre2/Ogre2Camera.hh>
#include <gz/rendering/ogre2/Ogre2DepthCamera.hh>
#include <OgreRenderSystem.h>
#include <OgreTextureGpuManager.h>
#include <OgreTextureGpu.h>
#include <OgrePixelFormatGpuUtils.h>
#include <json/json.h>
namespace rosm {
class RenderReadback final:public Ogre::Camera::Listener {
 gz::common::ConnectionPtr connection,teardown; unsigned updates{0};std::set<Ogre::Camera *> cameras;std::map<std::string,unsigned> passSamples;
 void cameraPostRenderScene(Ogre::Camera *camera) override {
  auto viewport=camera->getLastViewport();Json::Value row;row["camera"]=camera->getName();row["viewport_present"]=bool(viewport);
  if(viewport){auto target=viewport->getCurrentTarget();row["target_present"]=bool(target);if(target){row["texture_name"]=target->getNameStr();row["width"]=target->getWidth();row["height"]=target->getHeight();row["pixel_format"]=Ogre::PixelFormatGpuUtils::toString(target->getPixelFormat());row["resident"]=target->getResidencyStatus()==Ogre::GpuResidency::Resident;row["texture_requested_color_samples"]=target->getRequestedSampleDescription().getColourSamples();if(target->getResidencyStatus()==Ogre::GpuResidency::Resident){row["actual_color_samples"]=target->getSampleDescription().getColourSamples();row["actual_coverage_samples"]=target->getSampleDescription().getCoverageSamples();}}}
  auto key=camera->getName()+"/"+row.get("texture_name","unavailable").asString();if(passSamples[key]>=8)return;row["sample"]=++passSamples[key];Json::StreamWriterBuilder w;w["indentation"]="";std::ofstream("/evidence/camera-targets.jsonl",std::ios::app)<<Json::writeString(w,row)<<'\n';
 }
 void cameraDestroyed(Ogre::Camera *camera) override {cameras.erase(camera);}

 public:
 void Configure(gz::sim::EventManager &events) {
  connection=events.Connect<gz::sim::events::PostRender>([this](){Observe();});
  teardown=events.Connect<gz::sim::events::RenderTeardown>([this](){for(auto *c:cameras)c->removeListener(this);cameras.clear();});
 }
 void Observe(){
  ++updates;
  auto *base=gz::rendering::engine("ogre2");auto *engine=dynamic_cast<gz::rendering::Ogre2RenderEngine *>(base);if(!engine)return;
  Json::Value out;out["post_render_callback"]=updates;out["scope"]="construction-read-only-native-target-observation; configured source and parser fields separately bound";
  for(auto n:engine->FSAALevels())out["backend_fsaa_choices"].append(n);
  for(unsigned s=0;s<engine->SceneCount();++s){auto scene=engine->SceneByIndex(s);
   for(unsigned i=0;i<scene->SensorCount();++i){auto sensor=scene->SensorByIndex(i);auto camera=std::dynamic_pointer_cast<gz::rendering::Camera>(sensor);if(!camera)continue;
    Json::Value item;item["name"]=camera->Name();item["width"]=camera->ImageWidth();item["height"]=camera->ImageHeight();item["camera_requested_aa"]=camera->AntiAliasing();item["final_texture_gl_id"]=camera->RenderTextureGLId();Ogre::Camera *native=nullptr;
    if(auto rgb=std::dynamic_pointer_cast<gz::rendering::Ogre2Camera>(camera))native=rgb->OgreCamera();
    if(auto depth=std::dynamic_pointer_cast<gz::rendering::Ogre2DepthCamera>(camera))native=depth->OgreCamera();
    if(native){if(cameras.insert(native).second)native->addListener(this);item["ogre_camera_name"]=native->getName();auto viewport=native->getLastViewport();
     if(viewport){auto target=viewport->getCurrentTarget();if(target){auto &v=item["last_scene_viewport_target"];v["name"]=target->getNameStr();v["width"]=target->getWidth();v["height"]=target->getHeight();v["pixel_format"]=Ogre::PixelFormatGpuUtils::toString(target->getPixelFormat());v["resident"]=target->getResidencyStatus()==Ogre::GpuResidency::Resident;v["requested_color_samples"]=target->getRequestedSampleDescription().getColourSamples();if(target->getResidencyStatus()==Ogre::GpuResidency::Resident){v["actual_color_samples"]=target->getSampleDescription().getColourSamples();v["actual_coverage_samples"]=target->getSampleDescription().getCoverageSamples();}}}
    }
    out["cameras"].append(item);
   }
  }
  if(updates==2||updates==4||updates==8){
  auto manager=engine->OgreRoot()->getRenderSystem()->getTextureGpuManager();
  for(const auto &pair:manager->getEntries()){
   const auto &entry=pair.second;auto texture=entry.texture;if(!texture)continue;
   Json::Value item;item["resource_name"]=entry.name;item["resource_alias"]=entry.alias;item["texture_name"]=texture->getNameStr();item["width"]=texture->getWidth();item["height"]=texture->getHeight();item["pixel_format"]=Ogre::PixelFormatGpuUtils::toString(texture->getPixelFormat());
   item["resident"]=texture->getResidencyStatus()==Ogre::GpuResidency::Resident;
   auto requested=texture->getRequestedSampleDescription();item["texture_requested_color_samples"]=requested.getColourSamples();item["texture_requested_coverage_samples"]=requested.getCoverageSamples();
   if(texture->getResidencyStatus()==Ogre::GpuResidency::Resident){auto actual=texture->getSampleDescription();item["actual_color_samples"]=actual.getColourSamples();item["actual_coverage_samples"]=actual.getCoverageSamples();item["actual_max_samples"]=actual.getMaxSamples();item["actual_msaa_pattern"]=int(actual.getMsaaPattern());unsigned int glId=0;texture->getCustomAttribute("msFinalTextureBuffer",&glId);item["gl_id"]=glId;}
   out["textures"].append(item);
  }
   Json::StreamWriterBuilder snapshotWriter;snapshotWriter["indentation"]="  ";std::ofstream("/evidence/target-readback-"+std::to_string(updates)+".json")<<Json::writeString(snapshotWriter,out)<<'\n';
  }
  out.removeMember("textures");out["texture_inventory_snapshots"]="target-readback-2.json, target-readback-4.json, target-readback-8.json; resident inventories distinct from camera ownership";
  Json::StreamWriterBuilder writer;writer["indentation"]="  ";std::ofstream("/evidence/render-cameras.json")<<Json::writeString(writer,out)<<'\n';
 }
};
}
