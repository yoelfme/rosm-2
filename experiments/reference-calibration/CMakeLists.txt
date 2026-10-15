cmake_minimum_required(VERSION 3.22)
project(rosm2_reference_calibration LANGUAGES CXX)

find_package(gz-sim8 8.15.0 EXACT REQUIRED)
find_package(PkgConfig REQUIRED)
find_package(ZLIB REQUIRED)
pkg_check_modules(JSONCPP REQUIRED IMPORTED_TARGET jsoncpp)

add_library(calibration-observer SHARED observer.cc)
target_compile_features(calibration-observer PRIVATE cxx_std_17)
target_compile_options(calibration-observer PRIVATE -Wall -Wextra -Wpedantic)
target_link_libraries(calibration-observer PRIVATE gz-sim8::gz-sim8
  gz-plugin2::register PkgConfig::JSONCPP ZLIB::ZLIB)
