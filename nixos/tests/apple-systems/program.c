/* A small arm64 program for Darwin, of our own: it calls Apple's kernel
 * directly, finds the device's display and draws moving pictures on it. It
 * takes a system's place in the tests, as nothing of Apple's may run there.
 */
#include "darwin.h"
#include "words.h"

struct picture {
  u32 *pixels;
  u32 id;
  u64 row;
};

static u32 number(char *to, u32 at, const char *key, u64 value) {
  char digits[20];
  int count = 0;
  at = text(to, at, "<key>");
  at = text(to, at, key);
  at = text(to, at, "</key><integer size=\"32\">");
  do
    digits[count++] = '0' + value % 10;
  while (value /= 10);
  while (count)
    to[at++] = digits[--count];
  return text(to, at, "</integer>");
}

/* An IOSurface, which is memory that a display can show. */
static struct picture surface(u32 surfaces, u32 width, u32 height) {
  static char wanted[1024];
  static u64 made[64];
  u64 none = 0, row = (width * 4 + 63) & ~63ul;
  u32 at = text(wanted, 0, "<dict>");
  at = number(wanted, at, "IOSurfaceWidth", width);
  at = number(wanted, at, "IOSurfaceHeight", height);
  at = number(wanted, at, "IOSurfaceBytesPerRow", row);
  at = number(wanted, at, "IOSurfaceBytesPerElement", 4);
  at = number(wanted, at, "IOSurfacePixelFormat", 0x42475241); /* BGRA */
  at = number(wanted, at, "IOSurfaceAllocSize", row * height);
  at = text(wanted, at, "</dict>");
  wanted[at++] = 0;
  method(surfaces, 0, (struct in){&none, 1, wanted, at},
         (struct out){0, 0, made, sizeof made});
  return (struct picture){(u32 *)made[0], made[3], row};
}

static void draw(struct picture to, u32 width, u32 height, u32 turn) {
  u64 row = to.row / 4;
  for (u32 y = 0; y < height; y++)
    for (u32 x = 0; x < width; x++)
      to.pixels[y * row + x] = 0xff000000 | (20 + y * 50 / height) << 16 |
                               (40 + x * 60 / width) << 8 |
                               (90 + y * 90 / height);
  u32 *corner = to.pixels + height / 4 * row + (width - WORDS_WIDTH) / 2;
  for (u32 y = 0; y < WORDS_HEIGHT; y++)
    for (u32 x = 0; x < WORDS_WIDTH; x++)
      if (words[y * (WORDS_WIDTH / 8) + x / 8] >> (7 - x % 8) & 1)
        corner[y * row + x] = 0xffffffff;
  corner = to.pixels + height * 2 / 3 * row + 20 + turn * 24 % (width - 160);
  for (u32 y = 0; y < 120; y++)
    for (u32 x = 0; x < 120; x++)
      corner[y * row + x] = 0xfffa8072;
}

/* Puts a picture on the display. The state has the length of tvOS 27.3's,
 * which ikernel reads alike for every device. */
static void show(u32 display, struct picture shown, u32 width, u32 height) {
  static u32 state[0x830 / 4];
  u64 swap = 0;
  method(display, 4, (struct in){0}, (struct out){&swap, 1, 0, 0});
  state[0xd8 / 4] = swap;
  state[0xdc / 4] = shown.id;
  /* Which part of the picture, and where it goes. */
  state[0xec / 4 + 2] = state[0x14c / 4 + 2] = width;
  state[0xec / 4 + 3] = state[0x14c / 4 + 3] = height;
  method(display, 5, (struct in){0, 0, state, sizeof state}, (struct out){0});
}

__attribute__((section(".text.start"), noreturn)) void _start(void) {
  say("running");
  u32 devices = devices_port();
  u32 display = open_service(devices, "IOMobileFramebufferShim");
  u32 surfaces = open_service(devices, "IOSurfaceRoot");
  u64 size[2] = {0}, on = 1;
  if (method(display, 8, (struct in){0}, (struct out){size, 2, 0, 0}))
    stop("no display");
  struct picture pictures[2];
  for (int i = 0; i < 2; i++)
    pictures[i] = surface(surfaces, size[0], size[1]);
  method(display, 12, (struct in){&on, 1, 0, 0}, (struct out){0});
  for (u32 turn = 0;; turn++) {
    draw(pictures[turn & 1], size[0], size[1], turn);
    show(display, pictures[turn & 1], size[0], size[1]);
    if (!turn)
      say("drawing");
    rest(100000);
  }
}
