// Mesh URI resolution against the server's GZ_SIM_RESOURCE_PATH list (#183).
// Plain C++17 so resolve_test.cc checks it without a renderer.
#pragma once
#include <filesystem>
#include <string>
#include <vector>

inline std::vector<std::string> splitResourcePath(const std::string &list) {
  std::vector<std::string> paths;
  size_t start = 0;
  while (start <= list.size()) {
    auto end = list.find(':', start);
    if (end == std::string::npos)
      end = list.size();
    if (end > start)
      paths.push_back(list.substr(start, end - start));
    start = end + 1;
  }
  return paths;
}

// The diagnostic for a URI that resolves to nothing; the caller prefixes
// the entity name.
inline std::string meshNotFound(const std::string &uri) {
  return "mesh " + uri + " not found";
}

// `model://authority/path`, any other `scheme://authority/path` such as
// `package://` (#338), and a relative path are searched under each list
// entry in order, as the server's gz-common lookup does; `file://` and an
// absolute path name the file. Empty when no candidate exists, so the
// caller can name the URI in a diagnostic. In a searched URI a `..` segment
// would leave the roots, so it resolves to nothing; an absolute path names any file already, and the server sends
// one with `..` when a resource path has one (#314). The lookups never
// throw: an unreadable root is a missing candidate.
inline std::string resolveMeshUri(const std::string &uri,
                                  const std::vector<std::string> &paths) {
  namespace fs = std::filesystem;
  if (uri.empty())
    return "";
  std::error_code ec;
  const std::string file = "file://";
  if (uri.rfind(file, 0) == 0 || uri[0] == '/') {
    auto path = uri.rfind(file, 0) == 0 ? uri.substr(file.size()) : uri;
    return fs::exists(path, ec) ? path : "";
  }
  auto scheme = uri.find("://");
  auto tail = scheme == std::string::npos ? uri : uri.substr(scheme + 3);
  for (const auto &segment : fs::path(tail))
    if (segment == "..")
      return "";
  for (const auto &root : paths) {
    auto candidate = fs::path(root) / tail;
    if (fs::exists(candidate, ec))
      return candidate.string();
  }
  return "";
}
