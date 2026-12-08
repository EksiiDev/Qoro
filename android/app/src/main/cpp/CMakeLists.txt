cmake_minimum_required(VERSION 3.22.1)
project(qoro_oboe LANGUAGES CXX)

find_package(oboe REQUIRED CONFIG)

add_library(qoro_core SHARED IMPORTED)
set_target_properties(qoro_core PROPERTIES
    IMPORTED_LOCATION "${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libqoro_core.so"
    IMPORTED_SONAME "libqoro_core.so"
)

add_library(qoro_oboe SHARED
    oboe_bridge.cpp
)

target_include_directories(qoro_oboe PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../crates/qoro-core/include"
)

target_link_libraries(qoro_oboe
    oboe::oboe
    qoro_core
    log
)
