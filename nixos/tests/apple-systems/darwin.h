/* What program.c needs of Darwin: its calls, and messages to its devices. */
typedef unsigned long u64;
typedef unsigned u32;
typedef unsigned char u8;

/* Negative numbers are Mach's calls, the others are BSD's. */
enum call {
  TASK_SELF = -28,
  HOST_SELF = -29,
  REPLY_PORT = -26,
  MACH_MSG = -31,
  EXIT = 1,
  WRITE = 4,
  SELECT = 93,
};

static u64 call(long number, u64 a, u64 b, u64 c, u64 d, u64 e) {
  register u64 x0 asm("x0") = a, x1 asm("x1") = b, x2 asm("x2") = c,
                  x3 asm("x3") = d, x4 asm("x4") = e, x5 asm("x5") = 0,
                  x6 asm("x6") = 0;
  register long x16 asm("x16") = number;
  asm volatile("svc #0x80"
               : "+r"(x0), "+r"(x1), "+r"(x2), "+r"(x3), "+r"(x4), "+r"(x5),
                 "+r"(x6), "+r"(x16)
               :
               : "cc", "memory", "x17");
  return x0;
}

static u32 text(char *to, u32 at, const char *from) {
  while (*from)
    to[at++] = *from++;
  return at;
}

static void say(const char *what) {
  char line[80];
  u32 end = text(line, text(line, text(line, 0, "test program: "), what), "\n");
  call(WRITE, 1, (u64)line, end, 0, 0);
}

static void stop(const char *why) {
  say(why);
  call(EXIT, 1, 0, 0, 0, 0);
}

static void rest(u64 microseconds) {
  u64 time[2] = {0, microseconds};
  call(SELECT, 0, 0, 0, 0, (u64)time);
}

/* The message being written or read, as MIG lays it out. */
static _Alignas(8) u8 message[8192];
static u32 end;

static void put(u32 value) {
  *(u32 *)(message + end) = value;
  end += 4;
}

static void put_long(u64 value) {
  put(value);
  put(value >> 32);
}

static void put_bytes(const void *from, u32 size) {
  for (u32 i = 0; i < size; i++)
    message[end++] = ((const u8 *)from)[i];
  while (end & 3)
    message[end++] = 0;
}

static void begin(u32 port, u32 id, u32 has_ports) {
  static u32 reply;
  if (!reply)
    reply = call(REPLY_PORT, 0, 0, 0, 0, 0);
  end = 0;
  /* A copy of the port's right, and one to answer with. */
  put(19 | 21 << 8 | has_ports << 31);
  put(0);
  put(port);
  put(reply);
  put(0);
  put(id);
}

/* How the numbers after it are written: this computer's own way. */
static void put_format(void) {
  put(0);
  put(1);
}

/* Sends the message and reads the answer in its place. */
static void ask(void) {
  ((u32 *)message)[1] = end;
  u32 reply = ((u32 *)message)[3];
  if (call(MACH_MSG, (u64)message, 3, end, sizeof message, reply))
    stop("a message was not answered");
}

/* The first port of an answer. */
static u32 port(void) { return ((u32 *)message)[7]; }

static u32 devices_port(void) {
  begin(call(HOST_SELF, 0, 0, 0, 0, 0), 205, 0); /* host_get_io_main */
  ask();
  return port();
}

static u32 open_service(u32 devices, const char *name) {
  char wanted[160];
  u32 size = text(wanted, 0, "<dict><key>IOProviderClass</key><string>");
  size = text(wanted, text(wanted, size, name), "</string></dict>");
  wanted[size++] = 0;
  begin(devices, 2873, 0); /* io_service_get_matching_service */
  put_format();
  put(0);
  put(size);
  put_bytes(wanted, size);
  ask();
  begin(port(), 2862, 1); /* io_service_open_extended */
  put(2);
  put(call(TASK_SELF, 0, 0, 0, 0, 0));
  put(0);
  put(19 << 16);
  put_long(0);
  put(1 << 24 | 1 << 8);
  put(0);
  put_format();
  put(0);
  put_format();
  put(0);
  ask();
  return port();
}

struct in {
  const u64 *numbers;
  u32 count;
  const void *bytes;
  u32 size;
};

struct out {
  u64 *numbers;
  u32 count;
  void *bytes;
  u32 size;
};

/* io_connect_method: one of a device's functions; 0 when it went well. */
static u32 method(u32 device, u32 which, struct in in, struct out out) {
  begin(device, 2865, 0);
  put_format();
  put(which);
  put(in.count);
  for (u32 i = 0; i < in.count; i++)
    put_long(in.numbers[i]);
  put(in.size);
  put_bytes(in.bytes, in.size);
  put_long(0);
  put_long(0);
  put(out.size);
  put(out.count);
  put_long(0);
  put_long(0);
  ask();
  u32 *answer = (u32 *)message + 8;
  if (*answer)
    return *answer;
  u32 size = *++answer;
  u8 *bytes = (u8 *)++answer;
  for (u32 i = 0; i < size && i < out.size; i++)
    ((u8 *)out.bytes)[i] = bytes[i];
  answer += (size + 3) / 4;
  u32 count = *answer++;
  for (u32 i = 0; i < count && i < out.count; i++)
    out.numbers[i] = answer[2 * i] | (u64)answer[2 * i + 1] << 32;
  return 0;
}

/* What the compiler calls on its own. */
void *memset(void *to, int value, u64 size) {
  for (volatile u8 *at = to; size--;)
    *at++ = value;
  return to;
}

void *memcpy(void *to, const void *from, u64 size) {
  const u8 *next = from;
  for (volatile u8 *at = to; size--;)
    *at++ = *next++;
  return to;
}
