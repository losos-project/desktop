/* Copyright 2026 The LosOS Desktop contributors
 * SPDX-License-Identifier: MIT
 *
 * Making the renderer: without windows-card-server, or when the person keeps
 * Windows off the card, there is none and Vulkan has no device here.
 */

#include "vn_renderer_losos.h"

static void
losos_destroy(struct vn_renderer *renderer, const VkAllocationCallbacks *alloc)
{
   struct losos *losos = (struct losos *)renderer;
   if (losos->shmem_cache.initialized)
      vn_renderer_shmem_cache_fini(&losos->shmem_cache);
   losos_disconnect(losos);
   mtx_destroy(&losos->allocate_mutex);
   mtx_destroy(&losos->write_mutex);
   mtx_destroy(&losos->submit_mutex);
   mtx_destroy(&losos->mutex);
   cnd_destroy(&losos->changed);
   vk_free(alloc, losos);
}

static void
losos_init_info(struct losos *losos)
{
   struct vn_renderer_info *info = &losos->base.info;
   const struct virgl_renderer_capset_venus *capset = &losos->answer.capset;

   /* virtio-gpu's numbers, which programs know Venus by. */
   info->pci.vendor_id = 0x1af4;
   info->pci.device_id = 0x1050;
   info->has_timeline_sync = true;
   info->has_guest_vram = true;
   info->max_timeline_count = MIN2(losos->answer.timelines, LOSOS_MAX_RINGS);

   info->wire_format_version = capset->wire_format_version;
   info->vk_xml_version = capset->vk_xml_version;
   info->vk_ext_command_serialization_spec_version =
      capset->vk_ext_command_serialization_spec_version;
   info->vk_mesa_venus_protocol_spec_version =
      capset->vk_mesa_venus_protocol_spec_version;
   memcpy(info->vk_extension_mask, capset->vk_extension_mask1,
          sizeof(capset->vk_extension_mask1));
}

VkResult
vn_renderer_create_losos(struct vn_instance *instance,
                         const VkAllocationCallbacks *alloc,
                         struct vn_renderer **renderer)
{
   struct losos *losos = vk_zalloc(alloc, sizeof(*losos), VN_DEFAULT_ALIGN,
                                   VK_SYSTEM_ALLOCATION_SCOPE_INSTANCE);
   if (!losos)
      return VK_ERROR_OUT_OF_HOST_MEMORY;

   losos->instance = instance;
   losos->pipe = INVALID_HANDLE_VALUE;
   mtx_init(&losos->mutex, mtx_plain);
   mtx_init(&losos->write_mutex, mtx_plain);
   mtx_init(&losos->submit_mutex, mtx_plain);
   mtx_init(&losos->allocate_mutex, mtx_plain);
   cnd_init(&losos->changed);

   if (!losos_connect(losos)) {
      losos_destroy(&losos->base, alloc);
      return VK_ERROR_INITIALIZATION_FAILED;
   }

   losos_init_info(losos);
   losos_init_memory(losos);
   losos_init_sync(losos);
   losos->base.ops.destroy = losos_destroy;
   *renderer = &losos->base;
   return VK_SUCCESS;
}
