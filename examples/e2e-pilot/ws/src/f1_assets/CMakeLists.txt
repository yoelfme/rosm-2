cmake_minimum_required(VERSION 3.16)
project(f1_assets NONE)

find_package(ament_cmake REQUIRED)
find_program(XACRO xacro REQUIRED)
find_program(PATCH patch PATHS /usr/bin REQUIRED)
find_package(Python3 REQUIRED COMPONENTS Interpreter)

# Downloads live beside the sources, not in the build folder: every Build
# gets a new build folder, and a rebuild without network reuses them.
set(cache "${CMAKE_CURRENT_SOURCE_DIR}/.download")
set(stage "${CMAKE_CURRENT_BINARY_DIR}/stage")
file(REMOVE_RECURSE "${stage}")

file(STRINGS assets.txt entries REGEX "^[0-9a-f]")
foreach(entry IN LISTS entries)
  string(REPLACE " " ";" fields "${entry}")
  list(GET fields 0 digest)
  list(GET fields 1 file)
  list(GET fields 2 url)
  set(cached "${cache}/${file}")
  set(actual "")
  if(EXISTS "${cached}")
    file(SHA256 "${cached}" actual)
  endif()
  if(NOT actual STREQUAL digest)
    message(STATUS "f1_assets: downloading ${url}")
    file(DOWNLOAD "${url}" "${cached}.part" STATUS status)
    list(GET status 0 code)
    if(NOT code EQUAL 0)
      file(REMOVE "${cached}.part")
      list(GET status 1 reason)
      message(FATAL_ERROR "f1_assets: cannot download ${url}: ${reason}")
    endif()
    file(SHA256 "${cached}.part" actual)
    if(NOT actual STREQUAL digest)
      file(REMOVE "${cached}.part")
      message(FATAL_ERROR "f1_assets: digest mismatch for ${file} from ${url}: expected ${digest}, got ${actual}")
    endif()
    file(RENAME "${cached}.part" "${cached}")
  endif()
  get_filename_component(dir "${stage}/${file}" DIRECTORY)
  file(COPY "${cached}" DESTINATION "${dir}")
endforeach()

execute_process(
  COMMAND "${PATCH}" -p1 -N -t -i "${CMAKE_CURRENT_SOURCE_DIR}/f1.patch"
  WORKING_DIRECTORY "${stage}"
  RESULT_VARIABLE result OUTPUT_VARIABLE output ERROR_VARIABLE output)
if(NOT result EQUAL 0)
  # BSD and GNU patch both name the reject file of each failed file.
  string(REGEX MATCHALL "rejects to (file )?'?[^'\n]+\\.rej" failed "${output}")
  string(REGEX REPLACE "rejects to (file )?'?([^'\n;]+)\\.rej" "\\2" failed "${failed}")
  message(FATAL_ERROR "f1_assets: f1.patch does not apply to ${failed}\n${output}")
endif()

set(urdf "${stage}/models/f1/f1.urdf")
execute_process(
  COMMAND "${XACRO}" f1.urdf.xacro ackermann:=true holonomic:=false camera:=true laser:=false -o "${urdf}"
  WORKING_DIRECTORY "${stage}/models/f1"
  RESULT_VARIABLE result)
if(NOT result EQUAL 0)
  message(FATAL_ERROR "f1_assets: xacro failed on ${stage}/models/f1/f1.urdf.xacro")
endif()
# Parsing drops the comments, which still quote xacro elements (#225: the
# helper reads the file literally).
execute_process(
  COMMAND "${Python3_EXECUTABLE}" -I -c "import sys,xml.etree.ElementTree as E;E.parse(sys.argv[1]).write(sys.argv[1],encoding='utf-8',xml_declaration=True)" "${urdf}"
  RESULT_VARIABLE result)
file(READ "${urdf}" text)
if(NOT result EQUAL 0 OR text MATCHES "xacro|\\$\\{|file:///home/ws")
  message(FATAL_ERROR "f1_assets: ${urdf} still holds xacro syntax or an absolute upstream path")
endif()

install(DIRECTORY "${stage}/models" "${stage}/worlds"
  DESTINATION share/${PROJECT_NAME}
  PATTERN "*.xacro" EXCLUDE)

ament_package()
