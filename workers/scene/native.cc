// Native visualization only: no physics controls and no ROS libraries.
#include "resolve.hh"
#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <csignal>
#include <cstdlib>
#include <deque>
#include <fcntl.h>
#include <gz/common/MeshManager.hh>
#include <gz/msgs/Utility.hh>
#include <gz/msgs/empty.pb.h>
#include <gz/msgs/pose_v.pb.h>
#include <gz/msgs/scene.pb.h>
#include <gz/rendering.hh>
#include <gz/rendering/OrbitViewController.hh>
#include <gz/transport/Node.hh>
#include <iostream>
#include <json/json.h>
#include <map>
#include <mutex>
#include <optional>
#include <set>
#include <sstream>
#include <stdexcept>
#include <sys/mman.h>
#include <sys/stat.h>
#include <thread>
#include <unistd.h>
#include <vector>

namespace r = gz::rendering;
namespace m = gz::math;
using Clock = std::chrono::steady_clock;
constexpr unsigned MAX_WIDTH = 1920, MAX_HEIGHT = 1080;
constexpr size_t SLOT_BYTES = size_t(MAX_WIDTH) * MAX_HEIGHT * 4;
constexpr size_t ENTITY_LIMIT = 512;
volatile std::sig_atomic_t stopped = 0;
int protocolFd = -1;
void stop(int) { stopped = 1; }
uint64_t ns() {
  return std::chrono::duration_cast<std::chrono::nanoseconds>(
             Clock::now().time_since_epoch())
      .count();
}
Json::Value number(uint64_t n) { return Json::Value(Json::UInt64(n)); }
void emit(Json::Value v) {
  Json::StreamWriterBuilder b;
  b["indentation"] = "";
  auto text = Json::writeString(b, v);
  if (text.size() > 60000)
    throw std::runtime_error("scene metadata exceeds 60KB bound");
  text += '\n';
  size_t sent = 0;
  while (sent < text.size()) {
    auto count = write(protocolFd, text.data() + sent, text.size() - sent);
    if (count <= 0)
      throw std::runtime_error("protocol output disconnected");
    sent += count;
  }
}
struct Ring {
  unsigned char *data = nullptr;
  explicit Ring(const char *name) {
    int fd = shm_open(name, O_RDWR, 0);
    if (fd < 0)
      throw std::runtime_error("shared memory open failed");
    struct stat st{};
    if (fstat(fd, &st) != 0 ||
        st.st_size < static_cast<off_t>(3 * SLOT_BYTES) ||
        st.st_size >
            static_cast<off_t>(3 * SLOT_BYTES + sysconf(_SC_PAGESIZE))) {
      close(fd);
      throw std::runtime_error("shared memory length mismatch");
    }
    auto p = mmap(nullptr, 3 * SLOT_BYTES, PROT_READ | PROT_WRITE, MAP_SHARED,
                  fd, 0);
    close(fd);
    if (p == MAP_FAILED)
      throw std::runtime_error("shared memory map failed");
    data = static_cast<unsigned char *>(p);
  }
  ~Ring() {
    if (data)
      munmap(data, 3 * SLOT_BYTES);
  }
};
struct LivePoses {
  std::mutex mutex;
  std::map<uint64_t, m::Pose3d> latest;
  uint64_t messages = 0, last = 0;
  bool overflow = false;
  void receive(const gz::msgs::Pose_V &msg) {
    std::lock_guard<std::mutex> lock(mutex);
    ++messages;
    last = ns();
    for (const auto &p : msg.pose()) {
      if (latest.size() >= ENTITY_LIMIT && !latest.count(p.id())) {
        overflow = true;
        return;
      }
      latest[p.id()] = gz::msgs::Convert(p);
    }
  }
};
struct Entity {
  r::VisualPtr node;
  uint64_t parent;
  std::string name, kind, signature;
  // What this entity shows approximately or not at all (#183), for the state.
  std::vector<std::string> diagnostics;
};
struct Scene {
  r::ScenePtr scene;
  std::map<uint64_t, Entity> entities;
  std::map<unsigned, uint64_t> pickIds;
  std::set<uint64_t> seen;
  std::map<uint64_t, std::pair<uint64_t, gz::msgs::Sensor>> sensors;
  std::map<uint64_t, r::LightPtr> lights;
  std::set<uint64_t> seenLights;
  // The server's own resource path list, handed over by the session (#183).
  std::vector<std::string> resourcePaths;
  // The window's `scene-sky` once it sent a theme (#356); it wins over the
  // world's background.
  std::optional<m::Color> sky;
  // The window's `scene-ground-fill` once it sent a theme (#359); it wins
  // over the material of each Z plane visual, the world's ground.
  std::optional<m::Color> ground;
  std::set<uint64_t> planes;
  std::set<std::string> loggedMeshes;
  // Filesystem faults of a periodic sync (#183), kept for the state: the
  // worker stays up and the entities keep their last state.
  std::vector<std::string> syncDiagnostics;
  explicit Scene(r::ScenePtr s) : scene(std::move(s)) {
    const char *list = std::getenv("GZ_SIM_RESOURCE_PATH");
    resourcePaths = splitResourcePath(list ? list : "");
  }
  r::VisualPtr entity(uint64_t id, uint64_t parent, const std::string &name,
                      const std::string &kind, const gz::msgs::Pose &pose) {
    if (id == 0 || (!entities.count(id) && entities.size() >= ENTITY_LIMIT))
      throw std::runtime_error("scene entity ID/capacity unsupported");
    if (!seen.insert(id).second)
      throw std::runtime_error("duplicate scene entity ID");
    if (!entities.count(id)) {
      auto node = scene->CreateVisual("entity_" + std::to_string(id));
      if (!node)
        throw std::runtime_error("native visual creation failed");
      entities.emplace(id, Entity{node, parent, name, kind, {}, {}});
      (parent ? entities.at(parent).node : scene->RootVisual())->AddChild(node);
      pickIds[node->Id()] = id;
    }
    auto &e = entities.at(id);
    if (e.parent != parent || e.kind != kind)
      throw std::runtime_error(
          "live entity reparent/type mutation unsupported");
    e.name = name;
    e.node->SetLocalPose(gz::msgs::Convert(pose));
    return e.node;
  }
  void visual(const gz::msgs::Visual &v, uint64_t parent) {
    auto node = entity(v.id(), parent, v.name(), "visual", v.pose());
    auto signature =
        v.geometry().SerializeAsString() + v.material().SerializeAsString();
    auto &e = entities.at(v.id());
    if (e.signature == signature)
      return;
    if (!e.signature.empty())
      throw std::runtime_error("live geometry/material mutation unsupported");
    e.signature = signature;
    e.diagnostics.clear();
    const auto &g = v.geometry();
    switch (g.type()) {
    case gz::msgs::Geometry::BOX:
      node->AddGeometry(scene->CreateBox());
      node->SetLocalScale(gz::msgs::Convert(g.box().size()));
      break;
    case gz::msgs::Geometry::SPHERE:
      node->AddGeometry(scene->CreateSphere());
      node->SetLocalScale(2 * g.sphere().radius(), 2 * g.sphere().radius(),
                          2 * g.sphere().radius());
      break;
    case gz::msgs::Geometry::CYLINDER:
      node->AddGeometry(scene->CreateCylinder());
      node->SetLocalScale(2 * g.cylinder().radius(), 2 * g.cylinder().radius(),
                          g.cylinder().length());
      break;
    case gz::msgs::Geometry::PLANE: {
      auto normal = gz::msgs::Convert(g.plane().normal());
      if (normal.Distance(m::Vector3d::UnitZ) > 1e-6)
        throw std::runtime_error("non-Z plane normal unsupported");
      node->AddGeometry(scene->CreatePlane());
      node->SetLocalScale(g.plane().size().x(), g.plane().size().y(), 1);
      planes.insert(v.id());
      break;
    }
    case gz::msgs::Geometry::MESH: {
      // gz-common's loaders through gz-rendering's descriptor; a mesh that
      // is not found or not loaded is a named diagnostic, never an exit.
      const auto &mesh = g.mesh();
      auto path = resolveMeshUri(mesh.filename(), resourcePaths);
      if (path.empty()) {
        e.diagnostics.push_back(v.name() + ": " + meshNotFound(mesh.filename()));
        break;
      }
      if (loggedMeshes.insert(mesh.filename()).second)
        std::cerr << "scene mesh " << mesh.filename() << " -> " << path
                  << std::endl;
      // The descriptor looks the mesh up by name; the manager loads it.
      r::MeshPtr loaded;
      if (gz::common::MeshManager::Instance()->Load(path)) {
        r::MeshDescriptor descriptor(path);
        descriptor.subMeshName = mesh.submesh();
        descriptor.centerSubMesh = mesh.center_submesh();
        loaded = scene->CreateMesh(descriptor);
      }
      if (!loaded) {
        e.diagnostics.push_back(v.name() + ": mesh " + mesh.filename() +
                                " not loaded");
        break;
      }
      node->AddGeometry(loaded);
      if (mesh.has_scale())
        node->SetLocalScale(gz::msgs::Convert(mesh.scale()));
      break;
    }
    default:
      throw std::runtime_error("unsupported authoritative geometry for " +
                               v.name() + ": " + std::to_string(g.type()));
    }
    if (v.has_material()) {
      const auto &source = v.material();
      // Textures, scripts and normal maps fall back to the plain colour,
      // each named in the state (#183).
      for (const auto &[present, feature] :
           std::initializer_list<std::pair<bool, const char *>>{
               {source.has_pbr(), "pbr"},
               {source.has_script(), "script"},
               {!source.normal_map().empty(), "normal_map"}})
        if (present)
          e.diagnostics.push_back(v.name() + ": material " + feature +
                                  " not rendered");
      auto material =
          scene->CreateMaterial("material_" + std::to_string(v.id()));
      if (source.has_ambient())
        material->SetAmbient(gz::msgs::Convert(source.ambient()));
      if (source.has_diffuse())
        material->SetDiffuse(gz::msgs::Convert(source.diffuse()));
      if (source.has_specular())
        material->SetSpecular(gz::msgs::Convert(source.specular()));
      if (source.has_emissive())
        material->SetEmissive(gz::msgs::Convert(source.emissive()));
      material->SetTransparency(v.transparency());
      material->SetCastShadows(v.cast_shadows());
      node->SetMaterial(material);
    }
    if (planes.count(v.id()))
      paintGround(v.id());
  }
  // shortcut: only Z plane visuals count as ground; a world whose ground is
  // a flat box keeps its own colour; widen when such a world is supported.
  void paintGround(uint64_t id) {
    if (!ground)
      return;
    auto node = entities.at(id).node;
    // The node holds its own clone of the world material, if it has one.
    auto material = node->Material();
    if (!material) {
      material = scene->CreateMaterial("material_" + std::to_string(id));
      node->SetMaterial(material, false);
    }
    material->SetAmbient(*ground);
    material->SetDiffuse(*ground);
  }
  // Directional, point and spot lights of the world and of links (#183):
  // pose, colours, attenuation, direction and cast_shadows as reported.
  void light(const gz::msgs::Light &l, uint64_t parent) {
    if (!seenLights.insert(l.id()).second)
      throw std::runtime_error("duplicate scene light ID");
    auto found = lights.find(l.id());
    if (found == lights.end()) {
      // Direction and cone are set on the typed light at creation; a cast
      // of the stored base pointer is not relied on.
      auto name = "light_" + std::to_string(l.id());
      auto direction = gz::msgs::Convert(l.direction());
      r::LightPtr created;
      switch (l.type()) {
      case gz::msgs::Light::DIRECTIONAL: {
        auto directional = scene->CreateDirectionalLight(name);
        if (directional)
          directional->SetDirection(direction);
        created = directional;
        break;
      }
      case gz::msgs::Light::POINT:
        created = scene->CreatePointLight(name);
        break;
      case gz::msgs::Light::SPOT: {
        auto spot = scene->CreateSpotLight(name);
        if (spot) {
          spot->SetDirection(direction);
          spot->SetInnerAngle(l.spot_inner_angle());
          spot->SetOuterAngle(l.spot_outer_angle());
          spot->SetFalloff(l.spot_falloff());
        }
        created = spot;
        break;
      }
      default:
        throw std::runtime_error("unsupported light type for " + l.name());
      }
      if (!created)
        throw std::runtime_error("native light creation failed");
      (parent ? entities.at(parent).node : scene->RootVisual())
          ->AddChild(created);
      found = lights.emplace(l.id(), created).first;
      std::cerr << "scene light " << l.name() << " type " << l.type()
                << " direction " << direction << " cast_shadows "
                << l.cast_shadows() << std::endl;
    }
    auto &light = found->second;
    light->SetLocalPose(gz::msgs::Convert(l.pose()));
    if (l.has_diffuse())
      light->SetDiffuseColor(gz::msgs::Convert(l.diffuse()));
    if (l.has_specular())
      light->SetSpecularColor(gz::msgs::Convert(l.specular()));
    light->SetAttenuationConstant(l.attenuation_constant());
    light->SetAttenuationLinear(l.attenuation_linear());
    light->SetAttenuationQuadratic(l.attenuation_quadratic());
    light->SetAttenuationRange(l.range());
    light->SetCastShadows(l.cast_shadows());
  }
  void model(const gz::msgs::Model &model, uint64_t parent,
             unsigned depth = 0) {
    if (depth > 32)
      throw std::runtime_error("scene hierarchy depth exceeds bound");
    entity(model.id(), parent, model.name(), "model", model.pose());
    for (const auto &v : model.visual())
      visual(v, model.id());
    for (const auto &link : model.link()) {
      entity(link.id(), model.id(), link.name(), "link", link.pose());
      for (const auto &v : link.visual())
        visual(v, link.id());
      for (const auto &sensor : link.sensor()) {
        if (sensors.size() >= 64)
          throw std::runtime_error("sensor metadata capacity exceeded");
        sensors[sensor.id()] = {link.id(), sensor};
      }
      for (const auto &l : link.light())
        light(l, link.id());
    }
    for (const auto &child : model.model())
      this->model(child, model.id(), depth + 1);
  }
  void sync(const gz::msgs::Scene &source) {
    seen.clear();
    seenLights.clear();
    sensors.clear();
    if (source.has_ambient())
      scene->SetAmbientLight(gz::msgs::Convert(source.ambient()));
    if (sky)
      scene->SetBackgroundColor(*sky);
    else if (source.has_background())
      scene->SetBackgroundColor(gz::msgs::Convert(source.background()));
    for (const auto &model : source.model())
      this->model(model, 0);
    for (const auto &l : source.light())
      light(l, 0);
    // Lights go before the visuals they may hang from.
    for (auto it = lights.begin(); it != lights.end();)
      if (seenLights.count(it->first))
        ++it;
      else {
        scene->DestroyLight(it->second, false);
        it = lights.erase(it);
      }
    std::vector<uint64_t> removed;
    for (const auto &[id, e] : entities)
      if (!seen.count(id))
        removed.push_back(id);
    // Remove leaf-first; a parent destroy must not invalidate child bookkeeping
    // first.
    auto depth = [&](uint64_t id) {
      unsigned depth = 0;
      while (entities.at(id).parent) {
        id = entities.at(id).parent;
        ++depth;
      }
      return depth;
    };
    std::sort(removed.begin(), removed.end(),
              [&](uint64_t a, uint64_t b) { return depth(a) > depth(b); });
    for (auto id : removed) {
      auto &e = entities.at(id);
      pickIds.erase(e.node->Id());
      scene->DestroyVisual(e.node, false);
      planes.erase(id);
      auto material = scene->Material("material_" + std::to_string(id));
      if (material)
        scene->DestroyMaterial(material);
      entities.erase(id);
    }
  }
  Json::Value state(uint64_t poseMessages) {
    Json::Value out;
    out["entities"] = Json::arrayValue;
    out["sensors"] = Json::arrayValue;
    // At most 32 diagnostics, then one line counting the rest: the list
    // rides a 64 KiB response line (#183).
    out["diagnostics"] = Json::arrayValue;
    std::vector<std::string> lines = syncDiagnostics;
    for (const auto &[id, e] : entities)
      lines.insert(lines.end(), e.diagnostics.begin(), e.diagnostics.end());
    for (size_t i = 0; i < lines.size() && i < 32; ++i)
      out["diagnostics"].append(lines[i]);
    if (lines.size() > 32)
      out["diagnostics"].append("and " + std::to_string(lines.size() - 32) +
                                " more");
    out["pose_messages"] = number(poseMessages);
    out["producer_pid"] = getpid();
    for (const auto &[id, sensor] : sensors) {
      Json::Value v;
      v["id"] = number(id);
      v["parent"] = number(sensor.first);
      v["name"] = sensor.second.name();
      v["type"] = sensor.second.type();
      auto p = entities.at(sensor.first).node->WorldPose() *
               gz::msgs::Convert(sensor.second.pose());
      v["position"] = Json::arrayValue;
      v["rotation_xyzw"] = Json::arrayValue;
      for (auto x : {p.Pos().X(), p.Pos().Y(), p.Pos().Z()})
        v["position"].append(x);
      for (auto x : {p.Rot().X(), p.Rot().Y(), p.Rot().Z(), p.Rot().W()})
        v["rotation_xyzw"].append(x);
      out["sensors"].append(v);
    }
    for (const auto &[id, e] : entities) {
      Json::Value v;
      v["id"] = number(id);
      v["parent"] = number(e.parent);
      v["name"] = e.name;
      v["kind"] = e.kind;
      auto p = e.node->WorldPose();
      v["position"] = Json::arrayValue;
      v["rotation_xyzw"] = Json::arrayValue;
      for (auto x : {p.Pos().X(), p.Pos().Y(), p.Pos().Z()})
        v["position"].append(x);
      for (auto x : {p.Rot().X(), p.Rot().Y(), p.Rot().Z(), p.Rot().W()})
        v["rotation_xyzw"].append(x);
      out["entities"].append(v);
    }
    return out;
  }
};

int run(int argc, char **argv) {
  if (argc != 6)
    throw std::runtime_error(
        "usage: scene-native SHM WORLD WIDTH HEIGHT RUN_GENERATION");
  Ring ring(argv[1]);
  std::string world = argv[2];
  unsigned width = std::stoul(argv[3]), height = std::stoul(argv[4]);
  uint64_t generation = std::stoull(argv[5]);
  if (width > MAX_WIDTH || height > MAX_HEIGHT || generation == 0)
    throw std::runtime_error("invalid viewport/generation");
  gz::common::Console::SetVerbosity(1);
  LivePoses poses;
  gz::transport::Node transport;
  if (!transport.Subscribe("/world/" + world + "/pose/info",
                           &LivePoses::receive, &poses))
    throw std::runtime_error("pose subscription failed");
  gz::msgs::Scene source;
  bool serviceResult = false;
  if (!transport.Request("/world/" + world + "/scene/info", gz::msgs::Empty(),
                         1500, source, serviceResult) ||
      !serviceResult)
    throw std::runtime_error(
        "authoritative scene unavailable; world requires SceneBroadcaster");
  auto *engine = r::engine("ogre2", {{"metal", "1"}});
  if (!engine || engine->GraphicsAPI() != r::GraphicsAPI::METAL)
    throw std::runtime_error("native Ogre2 Metal renderer unavailable");
  struct EngineLifetime {
    ~EngineLifetime() { r::unloadEngine("ogre2"); }
  } lifetime;
  auto scene = engine->CreateScene("rosm_owned_scene");
  Scene model(scene);
  model.sync(source);
  auto camera = scene->CreateCamera("rosm_user_camera");
  camera->SetImageFormat(r::PF_R8G8B8);
  camera->SetHFOV(1.0);
  camera->SetNearClipPlane(.05);
  camera->SetFarClipPlane(1000);
  camera->SetAntiAliasing(2);
  scene->RootVisual()->AddChild(camera);
  r::OrbitViewController controller(camera);
  // A 1 m ground grid, so the user sees scale (#352), in the dark
  // `scene-grid` token until the window sends its theme (#356).
  auto gridMaterial = scene->CreateMaterial();
  gridMaterial->SetDiffuse(42 / 255., 49 / 255., 57 / 255.);
  gridMaterial->SetEmissive(42 / 255., 49 / 255., 57 / 255.);
  auto grid = scene->CreateGrid();
  grid->SetCellCount(100);
  grid->SetCellLength(1);
  grid->SetVerticalCellCount(0);
  auto gridVisual = scene->CreateVisual();
  gridVisual->AddGeometry(grid);
  gridVisual->SetMaterial(gridMaterial);
  gridVisual->SetLocalPosition(0, 0, .002);
  scene->RootVisual()->AddChild(gridVisual);
  // The Scene overlays (#354): /scan points, the /odom path as a flat strip and each /tf
  // frame's axes as solid quads (#357), in world coordinates and token colours
  // the window sends. Each is hidden while empty.
  struct Overlay {
    r::MarkerPtr marker;
    r::MaterialPtr material;
    r::VisualPtr visual;
  };
  std::map<std::string, Overlay> overlays;
  for (auto [name, type] : {std::pair{"scan", r::MarkerType::MT_POINTS},
                            std::pair{"path", r::MarkerType::MT_TRIANGLE_STRIP},
                            std::pair{"x", r::MarkerType::MT_TRIANGLE_LIST},
                            std::pair{"y", r::MarkerType::MT_TRIANGLE_LIST},
                            std::pair{"z", r::MarkerType::MT_TRIANGLE_LIST}}) {
    Overlay overlay{scene->CreateMarker(), scene->CreateMaterial(),
                    scene->CreateVisual()};
    overlay.marker->SetType(type);
    overlay.marker->SetSize(4);
    overlay.visual->AddGeometry(overlay.marker);
    // Shared, not cloned, so the colour each request sets is drawn (#350).
    overlay.visual->SetMaterial(overlay.material, false);
    overlay.visual->SetVisible(false);
    scene->RootVisual()->AddChild(overlay.visual);
    overlays[name] = overlay;
  }
  // The followed entity (0 for none) and its world position last frame (#248).
  uint64_t followed = 0;
  m::Vector3d followedAt;
  // Place the camera at its distance from the orbit target, at this yaw
  // and pitch (positive looks down), looking at the target. The pitch stays
  // between 5 and 89 degrees, so the camera is never below the target (#352).
  auto look = [&](double yaw, double pitch) {
    pitch = std::clamp(pitch, 5 * M_PI / 180, 89 * M_PI / 180);
    auto target = controller.Target();
    auto distance = std::max((camera->WorldPosition() - target).Length(), .1);
    camera->SetWorldPosition(
        target + distance * m::Vector3d(-std::cos(pitch) * std::cos(yaw),
                                        -std::cos(pitch) * std::sin(yaw),
                                        std::sin(pitch)));
    camera->SetWorldRotation(m::Quaterniond(0, pitch, yaw));
  };
  auto resetCamera = [&]() {
    followed = 0;
    camera->SetLocalPosition(-6, -8, 5);
    camera->SetLocalRotation(0, .42, .927);
    controller.SetTarget({0, 0, 1});
  };
  resetCamera();
  auto ray = scene->CreateRayQuery();
  ray->SetPreferGpu(true);
  auto setSize = [&]() {
    camera->SetImageWidth(std::max(width, 1u));
    camera->SetImageHeight(std::max(height, 1u));
    camera->SetAspectRatio(double(std::max(width, 1u)) / std::max(height, 1u));
  };
  setSize();
  auto image = camera->CreateImage();
  struct Slot {
    bool ready = false, leased = false;
    uint64_t lease = 0, sequence = 0, capture = 0;
    std::map<uint64_t, m::Pose3d> poses;
    m::Pose3d camera;
  };
  std::array<Slot, 3> slots;
  uint64_t sequence = 0, sizeGeneration = 1, nextLease = 0, dropped = 0,
           poseMessages = 0;
  bool visible = true;
  std::deque<Slot>
      pickSnapshots; // Four acquired frames, at most 512 poses each.
  auto descriptor = [&](size_t slot) {
    const auto &s = slots[slot];
    Json::Value d;
    d["version"] = 1;
    d["slot"] = number(slot);
    d["lease"] = number(s.lease);
    d["sequence"] = number(s.sequence);
    d["run_generation"] = number(generation);
    d["size_generation"] = number(sizeGeneration);
    d["width"] = width;
    d["height"] = height;
    d["stride"] = width * 4;
    d["length"] = number(size_t(width) * height * 4);
    d["format"] = "BGRA8";
    d["color_space"] = "sRGB";
    d["alpha"] = "opaque";
    d["capture_ns"] = number(s.capture);
    d["dropped"] = number(dropped);
    return d;
  };
  auto discard = [&]() {
    for (auto &s : slots) {
      if (s.leased)
        throw std::runtime_error("resize/visibility requires drained leases");
      if (s.ready)
        ++dropped;
      s.ready = false;
    }
  };
  Json::Value ready;
  ready["kind"] = "ready";
  ready["engine"] = "ogre2";
  ready["graphics_api"] = "metal";
  ready["source"] = "/world/" + world + "/scene/info";
  ready["transport_buffers"] = 3;
  emit(ready);
  auto nextRender = Clock::now(),
       nextScene = Clock::now() + std::chrono::seconds(1);
  int flags = fcntl(STDIN_FILENO, F_GETFL, 0);
  fcntl(STDIN_FILENO, F_SETFL, flags | O_NONBLOCK);
  std::string input;
  while (!stopped) {
    char data[4096];
    ssize_t count;
    while ((count = read(STDIN_FILENO, data, sizeof(data))) > 0) {
      input.append(data, count);
      if (input.size() > 65536)
        throw std::runtime_error("input queue exceeded bound");
    }
    if (count == 0)
      break;
    size_t newline;
    while ((newline = input.find('\n')) != std::string::npos) {
      std::istringstream stream(input.substr(0, newline));
      input.erase(0, newline + 1);
      Json::Value request, response;
      Json::CharReaderBuilder reader;
      std::string error;
      if (!Json::parseFromStream(reader, stream, &request, &error))
        throw std::runtime_error("invalid native request JSON");
      try {
        auto op = request["operation"].asString();
        const auto &a = request["arguments"];
        if (op == "frame") {
          int selected = -1;
          for (size_t i = 0; i < slots.size(); ++i)
            if (slots[i].ready && !slots[i].leased &&
                (selected < 0 || slots[i].sequence > slots[selected].sequence))
              selected = i;
          if (selected >= 0 && visible && width && height) {
            auto &s = slots[selected];
            s.leased = true;
            s.lease = ++nextLease;
            s.ready = false;
            pickSnapshots.push_back(s);
            if (pickSnapshots.size() > 4)
              pickSnapshots.pop_front();
            response["frame"] = descriptor(selected);
            for (auto &other : slots)
              if (other.ready) {
                other.ready = false;
                ++dropped;
              }
          } else
            response["frame"] = Json::nullValue;
          response["dropped"] = number(dropped);
        } else if (op == "release") {
          unsigned slot = a["slot"].asUInt();
          uint64_t lease = a["lease"].asUInt64();
          if (slot >= 3 || !slots[slot].leased || slots[slot].lease != lease)
            throw std::runtime_error("invalid frame lease release");
          slots[slot].leased = false;
          response["released"] = number(lease);
        } else if (op == "scene") {
          response = model.state(poseMessages);
          response["sequence"] = number(sequence);
          response["size_generation"] = number(sizeGeneration);
          response["camera_is_sensor"] = false;
          response["following"] =
              followed ? number(followed) : Json::Value(Json::nullValue);
          response["camera_position"] = Json::arrayValue;
          for (auto x : {camera->WorldPosition().X(), camera->WorldPosition().Y(),
                         camera->WorldPosition().Z()})
            response["camera_position"].append(x);
          response["visible"] = visible;
          response["dropped"] = number(dropped);
        } else if (op == "camera") {
          auto command = a["command"].asString();
          auto finite = [&](const char *field) {
            if (!a[field].isNumeric() || !std::isfinite(a[field].asDouble()))
              throw std::runtime_error("camera argument must be finite");
            return a[field].asDouble();
          };
          if (command == "orbit")
            controller.Orbit({std::clamp(finite("x"), -200.0, 200.0),
                              std::clamp(finite("y"), -200.0, 200.0)});
          else if (command == "look")
            look(finite("yaw"), finite("pitch"));
          else if (command == "pan") {
            controller.Pan({std::clamp(finite("x"), -200.0, 200.0),
                            std::clamp(finite("y"), -200.0, 200.0)});
            // A pan never takes the orbit target, and so the camera, below
            // the ground plane (#352).
            auto target = controller.Target();
            if (target.Z() < 0) {
              camera->SetWorldPosition(camera->WorldPosition() +
                                       m::Vector3d(0, 0, -target.Z()));
              controller.SetTarget({target.X(), target.Y(), 0});
            }
          }
          else if (command == "zoom")
            controller.Zoom(std::clamp(finite("amount"), -5.0, 5.0));
          else if (command == "theme") {
            auto color = [&](const char *field) {
              const auto &c = a[field];
              if (!c.isArray() || c.size() != 3)
                throw std::runtime_error("theme colour must be three numbers");
              std::array<double, 3> v;
              for (unsigned i = 0; i < 3; ++i) {
                if (!c[i].isNumeric() || !std::isfinite(c[i].asDouble()))
                  throw std::runtime_error("theme colour must be finite");
                v[i] = std::clamp(c[i].asDouble(), 0.0, 1.0);
              }
              return m::Color(v[0], v[1], v[2]);
            };
            auto grid = color("grid");
            gridMaterial->SetDiffuse(grid);
            gridMaterial->SetEmissive(grid);
            model.ground = color("ground");
            for (auto id : model.planes)
              model.paintGround(id);
            model.sky = color("sky");
            scene->SetBackgroundColor(*model.sky);
          }
          else if (command == "reset_camera")
            resetCamera();
          else if (command == "follow") {
            followed = 0;
            if (!a["entity"].isNull()) {
              auto found = model.entities.find(a["entity"].asUInt64());
              if (found == model.entities.end())
                throw std::runtime_error("entity absent or deleted");
              followed = found->first;
              followedAt = found->second.node->WorldPosition();
            }
          }
          else if (command == "focus") {
            auto found = model.entities.find(a["entity"].asUInt64());
            if (found == model.entities.end())
              throw std::runtime_error("entity absent or deleted");
            controller.SetTarget(found->second.node->WorldPosition());
            auto direction =
                found->second.node->WorldPosition() - camera->WorldPosition();
            look(std::atan2(direction.Y(), direction.X()),
                 std::atan2(-direction.Z(),
                            std::hypot(direction.X(), direction.Y())));
          } else if (command == "resize") {
            auto w = a["width"].asUInt(), h = a["height"].asUInt();
            if (w > MAX_WIDTH || h > MAX_HEIGHT)
              throw std::runtime_error(
                  "viewport exceeds 1920x1080 declared bound");
            discard();
            width = w;
            height = h;
            ++sizeGeneration;
            setSize();
            image = camera->CreateImage();
          } else if (command == "visible") {
            discard();
            visible = a["visible"].asBool();
          } else if (command == "pick") {
            auto requested = a["sequence"].asUInt64();
            response["requested_sequence"] = number(requested);
            response["sequence"] = number(requested);
            response["latest_sequence"] = number(sequence);
            response["run_generation"] = number(generation);
            response["size_generation"] = number(sizeGeneration);
            auto snapshot = std::find_if(
                pickSnapshots.begin(), pickSnapshots.end(),
                [&](const auto &s) { return s.sequence == requested; });
            response["stale"] = requested == 0 ||
                                snapshot == pickSnapshots.end() || !visible ||
                                !width || !height;
            if (snapshot != pickSnapshots.end() &&
                snapshot->poses.size() != model.entities.size())
              response["stale"] = true;
            response["entity"] = Json::nullValue;
            if (snapshot != pickSnapshots.end())
              for (const auto &[id, pose] : snapshot->poses)
                if (!model.entities.count(id))
                  response["stale"] = true;
            if (!response["stale"].asBool()) {
              // Ray query uses the geometry/camera belonging to the presented
              // frame, not a newer world pose.
              std::map<uint64_t, m::Pose3d> saved;
              for (const auto &[id, pose] : snapshot->poses) {
                saved[id] = model.entities.at(id).node->LocalPose();
                model.entities.at(id).node->SetLocalPose(pose);
              }
              auto savedCamera = camera->LocalPose();
              camera->SetLocalPose(snapshot->camera);
              camera->Capture(image);
              ray->SetFromCamera(camera,
                                 {2 * std::clamp(finite("x"), 0.0, 1.0) - 1,
                                  1 - 2 * std::clamp(finite("y"), 0.0, 1.0)});
              auto hit = ray->ClosestPoint();
              auto found = model.pickIds.find(hit.objectId);
              if (hit && found != model.pickIds.end())
                response["entity"] = number(found->second);
              for (const auto &[id, pose] : saved)
                model.entities.at(id).node->SetLocalPose(pose);
              camera->SetLocalPose(savedCamera);
            }
          } else
            throw std::runtime_error("unsupported camera command");
          if (command != "pick") {
            if (command == "resize" || command == "visible" ||
                command == "reset_camera")
              pickSnapshots.clear();
            discard();
            nextRender = Clock::now();
          }
          response["size_generation"] = number(sizeGeneration);
          auto p = camera->WorldPose();
          response["camera_position"] = Json::arrayValue;
          for (auto x : {p.Pos().X(), p.Pos().Y(), p.Pos().Z()})
            response["camera_position"].append(x);
          // The window draws its axis gizmo from these (#352).
          response["camera_yaw"] = p.Rot().Yaw();
          response["camera_pitch"] = p.Rot().Pitch();
        } else if (op == "overlay") {
          auto real = [](const Json::Value &v) {
            if (!v.isNumeric() || !std::isfinite(v.asDouble()))
              throw std::runtime_error("overlay values must be finite");
            return v.asDouble();
          };
          // Check every layer before any marker changes.
          for (const auto &[name, overlay] : overlays) {
            const auto &layer = a[name];
            if (!layer["points"].isArray() || layer["points"].size() % 3 ||
                layer["points"].size() > 3 * 2048 ||
                !layer["color"].isArray() || layer["color"].size() != 3)
              throw std::runtime_error(
                  "overlay layer needs xyz points and an rgb colour");
            for (const auto &v : layer["points"])
              real(v);
            for (const auto &v : layer["color"])
              real(v);
          }
          for (auto &[name, overlay] : overlays) {
            const auto &xyz = a[name]["points"], &rgb = a[name]["color"];
            m::Color color(real(rgb[0]), real(rgb[1]), real(rgb[2]));
            // Emissive only, so the light does not wash the token colour out (#350).
            overlay.material->SetDiffuse(m::Color::Black);
            overlay.material->SetAmbient(m::Color::Black);
            overlay.material->SetSpecular(m::Color::Black);
            overlay.material->SetEmissive(color);
            overlay.marker->ClearPoints();
            for (Json::ArrayIndex i = 0; i < xyz.size(); i += 3)
              overlay.marker->AddPoint(real(xyz[i]), real(xyz[i + 1]),
                                       real(xyz[i + 2]), color);
            overlay.visual->SetVisible(xyz.size() > 0);
          }
          // An empty Json::Value is written as `null`, which the worker
          // cannot report (#349).
          response["drawn"] = true;
          nextRender = Clock::now();
        } else
          throw std::runtime_error("unsupported native operation");
      } catch (const std::exception &e) {
        response = Json::Value();
        response["error"] = e.what();
      }
      emit(response);
    }
    if (Clock::now() >= nextScene) {
      // Full authoritative snapshot detects creation/deletion and proves server
      // liveness even paused.
      gz::msgs::Scene update;
      bool result = false;
      if (!transport.Request("/world/" + world + "/scene/info",
                             gz::msgs::Empty(), 500, update, result) ||
          !result)
        throw std::runtime_error(
            "scene server lost; cached frames invalidated");
      // A filesystem fault during a mesh lookup is a diagnostic, never an
      // exit; the deliberate geometry refusals still throw.
      try {
        model.sync(update);
      } catch (const std::filesystem::filesystem_error &e) {
        model.syncDiagnostics.push_back(std::string("scene sync: ") +
                                        e.what());
      }
      nextScene = Clock::now() + std::chrono::seconds(1);
      std::lock_guard<std::mutex> lock(poses.mutex);
      for (auto it = poses.latest.begin(); it != poses.latest.end();)
        if (!model.entities.count(it->first))
          it = poses.latest.erase(it);
        else
          ++it;
    }
    {
      std::lock_guard<std::mutex> lock(poses.mutex);
      poseMessages = poses.messages;
      if (poses.overflow)
        throw std::runtime_error("live pose capacity exceeded");
      for (const auto &[id, pose] : poses.latest) {
        auto found = model.entities.find(id);
        if (found != model.entities.end())
          found->second.node->SetLocalPose(pose);
      }
    }
    if (followed) {
      // The camera and its orbit target move by the entity's displacement, so
      // the operator's offset, orientation, orbit and zoom are kept (#248).
      auto found = model.entities.find(followed);
      if (found == model.entities.end())
        followed = 0;
      else {
        auto delta = found->second.node->WorldPosition() - followedAt;
        followedAt += delta;
        camera->SetWorldPosition(camera->WorldPosition() + delta);
        controller.SetTarget(controller.Target() + delta);
      }
    }
    if (visible && width && height && Clock::now() >= nextRender) {
      int selected = -1;
      for (size_t i = 0; i < slots.size(); ++i)
        if (!slots[i].leased &&
            (selected < 0 || slots[i].sequence < slots[selected].sequence))
          selected = i;
      if (selected < 0)
        ++dropped;
      else {
        auto &slot = slots[selected];
        if (slot.ready)
          ++dropped;
        camera->Capture(image);
        auto rgb = image.Data<unsigned char>();
        auto bgra = ring.data + selected * SLOT_BYTES;
        for (size_t p = 0; p < size_t(width) * height; ++p) {
          bgra[4 * p] = rgb[3 * p + 2];
          bgra[4 * p + 1] = rgb[3 * p + 1];
          bgra[4 * p + 2] = rgb[3 * p];
          bgra[4 * p + 3] = 255;
        }
        slot.sequence = ++sequence;
        slot.capture = ns();
        slot.ready = true;
        slot.camera = camera->LocalPose();
        slot.poses.clear();
        for (const auto &[id, e] : model.entities)
          slot.poses[id] = e.node->LocalPose();
      }
      nextRender = Clock::now() + std::chrono::milliseconds(33);
    }
    std::this_thread::sleep_for(std::chrono::milliseconds(1));
  }
  transport.Unsubscribe("/world/" + world + "/pose/info");
  return 0;
}
int main(int argc, char **argv) {
  protocolFd = dup(STDOUT_FILENO);
  dup2(STDERR_FILENO, STDOUT_FILENO);
  std::signal(SIGINT, stop);
  std::signal(SIGTERM, stop);
  try {
    return run(argc, argv);
  } catch (const std::exception &e) {
    Json::Value v;
    v["error"] = e.what();
    emit(v);
    return 1;
  }
}
