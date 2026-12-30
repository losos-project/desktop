/* Copyright 2026 The LosOS Desktop contributors
 * SPDX-License-Identifier: MIT
 *
 * Memory that this program and the graphics card share: views of sections
 * that windows-card-server made and told the PC the place of.
 */

#include "vn_renderer_losos.h"

/* Asks for `size` bytes and maps them. Returns NULL when there are none. */
static void *
losos_allocate(struct losos *losos, enum losos_use use, uint64_t size,
               uint32_t *out_res_id)
{
   const struct losos_allocate ask = { .use = use, .size = size };
   struct losos_allocated got = { 0 };

   mtx_lock(&losos->allocate_mutex);
   if (losos_send(losos, LOSOS_ALLOCATE, &ask, sizeof(ask), NULL, 0)) {
      mtx_lock(&losos->mutex);
      while (!losos->answered && !losos->lost)
         cnd_wait(&losos->changed, &losos->mutex);
      if (losos->answered)
         got = losos->allocated;
      losos->answered = false;
      mtx_unlock(&losos->mutex);
   }
   mtx_unlock(&losos->allocate_mutex);

   if (!got.section)
      return NULL;

   HANDLE section = (HANDLE)(uintptr_t)got.section;
   void *ptr = MapViewOfFile(section, FILE_MAP_READ | FILE_MAP_WRITE,
                             got.offset >> 32, (DWORD)got.offset, size);
   /* The view keeps the section; the server keeps it for the card. */
   CloseHandle(section);
   if (!ptr) {
      losos_send(losos, LOSOS_FREE, &got.res_id, sizeof(got.res_id), NULL,
                 0);
      return NULL;
   }

   *out_res_id = got.res_id;
   return ptr;
}

static void
losos_free(struct losos *losos, void *ptr, uint32_t res_id)
{
   UnmapViewOfFile(ptr);
   losos_send(losos, LOSOS_FREE, &res_id, sizeof(res_id), NULL, 0);
}

static void
losos_shmem_destroy_now(struct vn_renderer *renderer,
                        struct vn_renderer_shmem *shmem)
{
   struct losos *losos = (struct losos *)renderer;
   losos_free(losos, shmem->mmap_ptr, shmem->res_id);
   free(shmem);
}

static void
losos_shmem_destroy(struct vn_renderer *renderer,
                    struct vn_renderer_shmem *shmem)
{
   struct losos *losos = (struct losos *)renderer;
   if (!vn_renderer_shmem_cache_add(&losos->shmem_cache, shmem))
      losos_shmem_destroy_now(renderer, shmem);
}

static struct vn_renderer_shmem *
losos_shmem_create(struct vn_renderer *renderer, size_t size)
{
   struct losos *losos = (struct losos *)renderer;
   struct vn_renderer_shmem *shmem =
      vn_renderer_shmem_cache_get(&losos->shmem_cache, size);
   if (shmem) {
      shmem->refcount = VN_REFCOUNT_INIT(1);
      return shmem;
   }

   shmem = calloc(1, sizeof(*shmem));
   if (!shmem)
      return NULL;

   uint32_t res_id;
   shmem->mmap_ptr = losos_allocate(losos, LOSOS_USE_COMMANDS, size, &res_id);
   if (!shmem->mmap_ptr) {
      free(shmem);
      return NULL;
   }
   shmem->refcount = VN_REFCOUNT_INIT(1);
   shmem->res_id = res_id;
   shmem->mmap_size = size;
   return shmem;
}

static VkResult
losos_bo_create(struct vn_renderer *renderer,
                UNUSED struct vn_renderer_submit_batch *batch,
                VkDeviceSize size,
                UNUSED vn_object_id mem_id,
                UNUSED VkMemoryPropertyFlags flags,
                UNUSED VkExternalMemoryHandleTypeFlags external_handles,
                struct vn_renderer_bo **out_bo)
{
   struct losos *losos = (struct losos *)renderer;
   struct vn_renderer_bo *bo = calloc(1, sizeof(*bo));
   if (!bo)
      return VK_ERROR_OUT_OF_HOST_MEMORY;

   /* has_guest_vram: the memory is made here and the card imports it. */
   assert(!batch);
   uint32_t res_id;
   bo->mmap_ptr = losos_allocate(losos, LOSOS_USE_CARD, size, &res_id);
   if (!bo->mmap_ptr) {
      free(bo);
      return VK_ERROR_OUT_OF_DEVICE_MEMORY;
   }
   bo->refcount = VN_REFCOUNT_INIT(1);
   bo->res_id = res_id;
   bo->mmap_size = size;
   *out_bo = bo;
   return VK_SUCCESS;
}

static bool
losos_bo_destroy(struct vn_renderer *renderer, struct vn_renderer_bo *bo)
{
   losos_free((struct losos *)renderer, bo->mmap_ptr, bo->res_id);
   free(bo);
   return true;
}

static int
losos_bo_export_dma_buf(UNUSED struct vn_renderer *renderer,
                        UNUSED struct vn_renderer_bo *bo)
{
   return -1;
}

static void *
losos_bo_map(UNUSED struct vn_renderer *renderer, struct vn_renderer_bo *bo,
             void *placed_addr)
{
   return placed_addr ? NULL : bo->mmap_ptr;
}

/* The card and this program see the same cached memory. */
static void
losos_bo_coherent(UNUSED struct vn_renderer *renderer,
                  UNUSED struct vn_renderer_bo *bo,
                  UNUSED VkDeviceSize offset,
                  UNUSED VkDeviceSize size)
{
}

void
losos_init_memory(struct losos *losos)
{
   vn_renderer_shmem_cache_init(&losos->shmem_cache, &losos->base,
                                losos_shmem_destroy_now);
   losos->base.shmem_ops.create = losos_shmem_create;
   losos->base.shmem_ops.destroy = losos_shmem_destroy;
   losos->base.bo_ops.create_from_device_memory = losos_bo_create;
   losos->base.bo_ops.destroy = losos_bo_destroy;
   losos->base.bo_ops.export_dma_buf = losos_bo_export_dma_buf;
   losos->base.bo_ops.export_sync_file =
      vn_renderer_bo_export_sync_file_internal;
   losos->base.bo_ops.map = losos_bo_map;
   losos->base.bo_ops.flush = losos_bo_coherent;
   losos->base.bo_ops.invalidate = losos_bo_coherent;
}
