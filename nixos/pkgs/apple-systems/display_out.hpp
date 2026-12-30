// SPDX-License-Identifier: GPL-3.0-or-later

// iDroid's display_out.hpp hands frames to an Android app, which LosOS has none of. The kernel
// program copies them to our own window instead (its panel link), and the host is started
// without --display, so nothing here is ever called. It only has the names gpu-host.cpp needs.
#pragma once
#include <reims_vgpu.h>

#include <chrono>
#include <cstdint>
#include <string>

#include "display_link.h"
#include "gpu_link.h"
#include "swap_images.hpp"

class DisplayOut {
 public:
  using Shown = idroid::gpulink::Shown;
  using ReleaseFn = void (*)(void* ctx, uint64_t name, uint64_t value);
  using AdmitFn = bool (*)(void* ctx, uint64_t name);
  using ShowingFn = void (*)(void* ctx, bool showing, bool defers_color);

  explicit DisplayOut(void (*)(const char* fmt, ...)) {}
  bool start(uint32_t, uint32_t, const std::string&) { return false; }
  void* window() const { return nullptr; }
  uint32_t width() const { return 0; }
  uint32_t height() const { return 0; }
  RvgAndroidAhbSink ahb_sink() const { return {}; }
  int64_t display_period_ns() const { return 0; }
  bool showing() const { return false; }
  bool wait_until_showing(std::chrono::milliseconds) const { return false; }
  void set_release_callback(ReleaseFn, void*, AdmitFn = nullptr) {}
  void set_showing_callback(ShowingFn, void*) {}
  bool defers_color() const { return false; }
  bool defer_release(uint64_t, uint64_t, uint64_t) { return false; }
  void begin_unname(uint64_t) {}
  void end_unname(uint64_t) {}
  void note_presented(uint32_t, uint64_t = 0, const DisplayColorState& = {}) {}
  void forget_presented(uint32_t) {}
  void note_drawn(uint32_t) {}
  int take_shown(Shown*, int, uint64_t, unsigned) { return 0; }
  void hide() {}
};
