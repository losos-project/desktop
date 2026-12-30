/* Copyright 2026 The LosOS Desktop contributors
 * SPDX-License-Identifier: MIT
 *
 * The named pipe to windows-card-server: whole messages out, and a thread
 * that takes the answers in.
 */

#include "vn_renderer_losos.h"

/* The pipe is overlapped, so that writing never waits for a read. */
static bool
losos_transfer(struct losos *losos, bool out, HANDLE event, void *buf,
               uint32_t size)
{
   char *at = buf;
   while (size) {
      OVERLAPPED io = { .hEvent = event };
      DWORD done = 0;
      const BOOL ok = out ? WriteFile(losos->pipe, at, size, NULL, &io)
                          : ReadFile(losos->pipe, at, size, NULL, &io);
      if (!ok && GetLastError() != ERROR_IO_PENDING)
         return false;
      if (!GetOverlappedResult(losos->pipe, &io, &done, TRUE) || !done)
         return false;
      at += done;
      size -= done;
   }
   return true;
}

static void
losos_take(struct losos *losos, uint32_t kind, const void *body, uint32_t size)
{
   mtx_lock(&losos->mutex);
   if (kind == LOSOS_OPENED) {
      /* Only its start came when the program may not use the card. */
      memcpy(&losos->answer, body, MIN2(size, sizeof(losos->answer)));
      losos->opened = true;
   } else if (kind == LOSOS_ALLOCATED && size >= sizeof(losos->allocated)) {
      memcpy(&losos->allocated, body, sizeof(losos->allocated));
      losos->answered = true;
   } else if (kind == LOSOS_RETIRED && size >= sizeof(struct losos_retired)) {
      const struct losos_retired *done = body;
      if (done->ring_idx < LOSOS_MAX_RINGS)
         losos->retired[done->ring_idx] = done->fence;
   }
   cnd_broadcast(&losos->changed);
   mtx_unlock(&losos->mutex);
}

static int
losos_read(void *arg)
{
   struct losos *losos = arg;
   uint64_t body[512];
   struct losos_header head;

   u_thread_setname("losos-card");
   while (losos_transfer(losos, false, losos->read_event, &head,
                         sizeof(head)) &&
          head.size <= sizeof(body) &&
          losos_transfer(losos, false, losos->read_event, body, head.size))
      losos_take(losos, head.kind, body, head.size);

   mtx_lock(&losos->mutex);
   losos->lost = true;
   cnd_broadcast(&losos->changed);
   mtx_unlock(&losos->mutex);
   return 0;
}

bool
losos_send(struct losos *losos,
           enum losos_kind kind,
           const void *head,
           uint32_t head_size,
           const void *body,
           uint32_t body_size)
{
   const struct losos_header header = { kind, head_size + body_size };
   if (body_size > LOSOS_MAX_MESSAGE)
      return false;

   mtx_lock(&losos->write_mutex);
   bool ok = losos_transfer(losos, true, losos->write_event, (void *)&header,
                            sizeof(header));
   ok = ok && losos_transfer(losos, true, losos->write_event, (void *)head,
                             head_size);
   ok = ok && losos_transfer(losos, true, losos->write_event, (void *)body,
                             body_size);
   mtx_unlock(&losos->write_mutex);
   return ok;
}

bool
losos_connect(struct losos *losos)
{
   losos->write_event = CreateEventW(NULL, TRUE, FALSE, NULL);
   losos->read_event = CreateEventW(NULL, TRUE, FALSE, NULL);
   if (!losos->write_event || !losos->read_event)
      return false;

   /* Every pipe instance can be taken for a moment, never for long. */
   do {
      losos->pipe =
         CreateFileA(LOSOS_PIPE, FILE_GENERIC_READ | FILE_WRITE_DATA, 0, NULL,
                     OPEN_EXISTING, FILE_FLAG_OVERLAPPED, NULL);
   } while (losos->pipe == INVALID_HANDLE_VALUE &&
            GetLastError() == ERROR_PIPE_BUSY &&
            WaitNamedPipeA(LOSOS_PIPE, 2000));
   if (losos->pipe == INVALID_HANDLE_VALUE)
      return false;

   losos->reading =
      u_thread_create(&losos->reader, losos_read, losos) == thrd_success;
   if (!losos->reading)
      return false;

   const char *name = util_get_process_name();
   if (!name)
      name = "windows";
   if (!losos_send(losos, LOSOS_OPEN, name, strlen(name), NULL, 0))
      return false;

   mtx_lock(&losos->mutex);
   while (!losos->opened && !losos->lost)
      cnd_wait(&losos->changed, &losos->mutex);
   const bool ok = losos->opened && losos->answer.ok &&
                   losos->answer.capset.wire_format_version;
   mtx_unlock(&losos->mutex);
   return ok;
}

void
losos_disconnect(struct losos *losos)
{
   if (losos->reading) {
      /* A read that starts after the cancel is the reason for the loop. */
      do {
         CancelIoEx(losos->pipe, NULL);
      } while (WaitForSingleObject(losos->read_event, 1) == WAIT_TIMEOUT &&
               !losos->lost);
      thrd_join(losos->reader, NULL);
   }
   if (losos->pipe != INVALID_HANDLE_VALUE)
      CloseHandle(losos->pipe);
   if (losos->write_event)
      CloseHandle(losos->write_event);
   if (losos->read_event)
      CloseHandle(losos->read_event);
}
