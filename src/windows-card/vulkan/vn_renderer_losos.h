/* Copyright 2026 The LosOS Desktop contributors
 * SPDX-License-Identifier: MIT
 *
 * Venus' way from a Windows program to the PC's graphics card
 * (docs/windows-graphics.md). Commands and memory go through
 * windows-card-server, which this library reaches on a named pipe.
 */

#ifndef VN_RENDERER_LOSOS_H
#define VN_RENDERER_LOSOS_H

#include "vn_renderer_internal.h"

#include <windows.h>

#include "util/timespec.h"
#include "util/u_dynarray.h"
#include "util/u_process.h"
#include "virtio/virtio-gpu/venus_hw.h"

#define LOSOS_PIPE         "\\\\.\\pipe\\losos-card"
#define LOSOS_MAX_RINGS    64
#define LOSOS_MAX_MESSAGE  (1u << 20)

/* The kinds of message; src/windows-card/protocol has the same list. */
enum losos_kind {
   LOSOS_OPEN = 1,
   LOSOS_ALLOCATE = 2,
   LOSOS_FREE = 3,
   LOSOS_SUBMIT = 4,
   LOSOS_OPENED = 65,
   LOSOS_ALLOCATED = 66,
   LOSOS_RETIRED = 67,
};

struct losos_header {
   uint32_t kind;
   uint32_t size;
};

/* The renderer itself uses the first, and the card the second. */
enum losos_use {
   LOSOS_USE_COMMANDS = 1,
   LOSOS_USE_CARD = 2,
};

struct losos_allocate {
   uint32_t use;
   uint32_t pad;
   uint64_t size;
};

struct losos_submit {
   uint32_t ring_idx;
   uint32_t pad;
   uint64_t fence; /* 0 asks for none */
};

struct losos_opened {
   uint32_t ok;
   uint32_t timelines;
   struct virgl_renderer_capset_venus capset;
};

/* `section` is a handle in this process. All is 0 when there was no memory. */
struct losos_allocated {
   uint32_t res_id;
   uint32_t pad;
   uint64_t section;
   uint64_t offset;
};

struct losos_retired {
   uint32_t ring_idx;
   uint32_t pad;
   uint64_t fence;
};

/* A value that a sync takes once the renderer has retired a fence. */
struct losos_point {
   uint32_t ring_idx;
   uint64_t fence;
   uint64_t value;
};

struct losos_sync {
   struct vn_renderer_sync base;
   uint64_t value;
   struct util_dynarray points;
};

struct losos {
   struct vn_renderer base;
   struct vn_instance *instance;

   HANDLE pipe;
   mtx_t write_mutex;
   HANDLE write_event;
   HANDLE read_event;
   thrd_t reader;
   bool reading;

   /* What the reader learns; `changed` wakes every waiter. */
   mtx_t mutex;
   cnd_t changed;
   bool lost;
   bool opened;
   struct losos_opened answer;
   uint64_t fences[LOSOS_MAX_RINGS];
   uint64_t retired[LOSOS_MAX_RINGS];
   mtx_t submit_mutex;

   /* One allocation at a time asks and waits for its answer. */
   mtx_t allocate_mutex;
   bool answered;
   struct losos_allocated allocated;

   struct vn_renderer_shmem_cache shmem_cache;
};

/* vn_renderer_losos_pipe.c */
bool
losos_connect(struct losos *losos);
void
losos_disconnect(struct losos *losos);
bool
losos_send(struct losos *losos,
           enum losos_kind kind,
           const void *head,
           uint32_t head_size,
           const void *body,
           uint32_t body_size);

/* vn_renderer_losos_memory.c */
void
losos_init_memory(struct losos *losos);

/* vn_renderer_losos_sync.c */
void
losos_init_sync(struct losos *losos);

#endif
