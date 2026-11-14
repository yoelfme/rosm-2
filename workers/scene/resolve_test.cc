// Pure check of the mesh URI resolver; no renderer, no simulator.
// Usage: resolve_test FIXTURE_DIR, where FIXTURE_DIR holds cube/meshes/cube.stl.
#include "resolve.hh"
#include <cassert>
#include <iostream>
int main(int argc, char **argv) {
  assert(argc == 2);
  std::string root = argv[1], cube = root + "/cube/meshes/cube.stl";
  std::vector<std::string> paths = {"/nonexistent/first", root};
  // model:// joins the authority and the path under each list entry, in order.
  assert(resolveMeshUri("model://cube/meshes/cube.stl", paths) == cube);
  // package:// (a spawned SDF string, nav2_minimal_tb3_sim) is searched the
  // same way, as the server's gz-common lookup does (#338).
  assert(resolveMeshUri("package://cube/meshes/cube.stl", paths) == cube);
  assert(resolveMeshUri("package://cube/../cube/meshes/cube.stl", paths).empty());
  // A relative path is searched under the list the same way.
  assert(resolveMeshUri("cube/meshes/cube.stl", paths) == cube);
  // file:// and an absolute path name the file directly.
  assert(resolveMeshUri("file://" + cube, paths) == cube);
  assert(resolveMeshUri(cube, paths) == cube);
  // A file in no list entry resolves to nothing; the caller names the URI
  // in the diagnostic the header spells.
  assert(resolveMeshUri("model://cube/meshes/absent.stl", paths).empty());
  assert(meshNotFound("model://cube/meshes/absent.stl") ==
         "mesh model://cube/meshes/absent.stl not found");
  assert(resolveMeshUri("model://cube/meshes/cube.stl", {}).empty());
  assert(resolveMeshUri("", paths).empty());
  // A `..` segment never leaves the roots, even towards an existing file.
  assert(resolveMeshUri("model://cube/../cube/meshes/cube.stl", paths).empty());
  assert(resolveMeshUri("cube/../cube/meshes/cube.stl", paths).empty());
  // An absolute path with `..` names the file, as the server sends it when a
  // resource path has `..` (#314).
  auto dotted = root + "/cube/../cube/meshes/cube.stl";
  assert(resolveMeshUri("file://" + dotted, paths) == dotted);
  assert(resolveMeshUri(dotted, paths) == dotted);
  assert(resolveMeshUri(root + "/cube/../cube/meshes/absent.stl", paths).empty());
  // An unreadable root is a missing candidate, not an exception.
  std::vector<std::string> unreadable = {"/private/var/root", root};
  assert(resolveMeshUri("model://cube/meshes/cube.stl", unreadable) == cube);
  // The list is the server's variable, split on ':'; empty entries are skipped.
  assert(splitResourcePath(":/a::/b:") == (std::vector<std::string>{"/a", "/b"}));
  assert(splitResourcePath("").empty());
  std::cout << "resolve_test passed\n";
  return 0;
}
