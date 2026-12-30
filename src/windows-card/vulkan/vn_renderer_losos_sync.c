/* Copyright 2026 The LosOS Desktop contributors
 * SPDX-License-Identifier: MIT
 *
 * Syncs, kept here: the PC only says which fences the card has passed.
 */

#include "vn_renderer_losos.h"

/* Takes the values whose fences are retired. The mutex is held. */
static uint64_t
losos_sync_update(struct losos *losos, struct losos_sync *sync)
{
   util_dynarray_foreach_reverse (&sync->points, struct losos_point, point) {
      if (losos->retired[point->ring_idx] < point->fence)
         continue;
      sync->value = MAX2(sync->value, point->value);
      *point = util_dynarray_pop(&sync->points, struct losos_point);
   }
   return sync->value;
}

static VkResult
losos_submit(struct vn_renderer *renderer,
             const struct vn_renderer_submit_batch *batch)
{
   struct losos *losos = (struct losos *)renderer;
   const uint32_t ring = batch->ring_idx;
   if (ring >= LOSOS_MAX_RINGS)
      return VK_ERROR_DEVICE_LOST;

   /* Held over the send, so that a ring's fences go out in order. The
    * reader's own mutex is not: it has to go on while a send waits.
    */
   mtx_lock(&losos->submit_mutex);
   mtx_lock(&losos->mutex);
   struct losos_submit head = { .ring_idx = ring };
   if (batch->sync_count)
      head.fence = ++losos->fences[ring];
   for (uint32_t i = 0; i < batch->sync_count; i++) {
      struct losos_sync *sync = (struct losos_sync *)batch->syncs[i];
      const struct losos_point point = { ring, head.fence,
                                         batch->sync_values[i] };
      util_dynarray_append(&sync->points, point);
   }
   mtx_unlock(&losos->mutex);
   const bool ok = losos_send(losos, LOSOS_SUBMIT, &head, sizeof(head),
                              batch->cs_data, batch->cs_size);
   mtx_unlock(&losos->submit_mutex);
   return ok ? VK_SUCCESS : VK_ERROR_DEVICE_LOST;
}

static bool
losos_wait_done(struct losos *losos, const struct vn_renderer_wait *wait)
{
   for (uint32_t i = 0; i < wait->sync_count; i++) {
      struct losos_sync *sync = (struct losos_sync *)wait->syncs[i];
      const bool done =
         losos_sync_update(losos, sync) >= wait->sync_values[i];
      if (done == wait->wait_any)
         return done;
   }
   return !wait->wait_any;
}

static VkResult
losos_wait(struct vn_renderer *renderer, const struct vn_renderer_wait *wait)
{
   struct losos *losos = (struct losos *)renderer;
   const int64_t end = os_time_get_absolute_timeout(wait->timeout);
   VkResult result = VK_SUCCESS;

   mtx_lock(&losos->mutex);
   while (!losos_wait_done(losos, wait)) {
      if (losos->lost) {
         result = VK_ERROR_DEVICE_LOST;
         break;
      }
      if (end == OS_TIMEOUT_INFINITE) {
         cnd_wait(&losos->changed, &losos->mutex);
         continue;
      }
      const int64_t left = end - os_time_get_nano();
      if (left <= 0) {
         result = VK_TIMEOUT;
         break;
      }
      struct timespec until;
      timespec_get(&until, TIME_UTC);
      timespec_add_nsec(&until, &until, left);
      cnd_timedwait(&losos->changed, &losos->mutex, &until);
   }
   mtx_unlock(&losos->mutex);
   return result;
}

static VkResult
losos_sync_create(UNUSED struct vn_renderer *renderer, uint64_t initial_val,
                  struct vn_renderer_sync **out_sync)
{
   struct losos_sync *sync = calloc(1, sizeof(*sync));
   if (!sync)
      return VK_ERROR_OUT_OF_HOST_MEMORY;
   sync->value = initial_val;
   sync->points = UTIL_DYNARRAY_INIT;
   *out_sync = &sync->base;
   return VK_SUCCESS;
}

static void
losos_sync_destroy(UNUSED struct vn_renderer *renderer,
                   struct vn_renderer_sync *base)
{
   struct losos_sync *sync = (struct losos_sync *)base;
   util_dynarray_fini(&sync->points);
   free(sync);
}

static VkResult
losos_sync_write(struct vn_renderer *renderer, struct vn_renderer_sync *base,
                 uint64_t val)
{
   struct losos *losos = (struct losos *)renderer;
   struct losos_sync *sync = (struct losos_sync *)base;
   mtx_lock(&losos->mutex);
   sync->value = val;
   if (!val)
      util_dynarray_clear(&sync->points);
   cnd_broadcast(&losos->changed);
   mtx_unlock(&losos->mutex);
   return VK_SUCCESS;
}

static VkResult
losos_sync_reset(struct vn_renderer *renderer, struct vn_renderer_sync *base)
{
   return losos_sync_write(renderer, base, 0);
}

static VkResult
losos_sync_read(struct vn_renderer *renderer, struct vn_renderer_sync *base,
                uint64_t *val)
{
   struct losos *losos = (struct losos *)renderer;
   mtx_lock(&losos->mutex);
   *val = losos_sync_update(losos, (struct losos_sync *)base);
   const bool lost = losos->lost;
   mtx_unlock(&losos->mutex);
   return lost ? VK_ERROR_DEVICE_LOST : VK_SUCCESS;
}

void
losos_init_sync(struct losos *losos)
{
   losos->base.ops.submit = losos_submit;
   losos->base.ops.wait = losos_wait;
   losos->base.sync_ops.create = losos_sync_create;
   losos->base.sync_ops.destroy = losos_sync_destroy;
   losos->base.sync_ops.reset = losos_sync_reset;
   losos->base.sync_ops.read = losos_sync_read;
   losos->base.sync_ops.write = losos_sync_write;
}
