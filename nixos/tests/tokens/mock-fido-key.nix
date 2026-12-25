# A FIDO2 key on uhid. One report per message, which INIT's and
# getInfo's answers fit in.
{ pkgs }:

pkgs.writers.writePython3Bin "mock-fido-key" { } ''
  import os
  import struct

  EVENT = 4376
  DESCRIPTOR = bytes([
      0x06, 0xd0, 0xf1, 0x09, 0x01, 0xa1, 0x01,
      0x09, 0x20, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x40,
      0x81, 0x02,
      0x09, 0x21, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x40,
      0x91, 0x02,
      0xc0,
  ])
  AAGUID = bytes(range(16))
  # getInfo: {1: ["FIDO_2_0"], 3: AAGUID}
  INFO = b"\xa2\x01\x81\x68FIDO_2_0\x03\x50" + AAGUID
  CHANNEL = b"\x00\x00\x00\x07"

  fd = os.open("/dev/uhid", os.O_RDWR)


  def event(kind, payload):
      head = struct.pack("<I", kind) + payload
      return head + bytes(EVENT - len(head))


  create = struct.pack(
      "<128s64s64sHHIIII", b"Test FIDO key", b"usb-test", b"",
      len(DESCRIPTOR), 3, 0x1234, 0x5678, 0, 0,
  ) + DESCRIPTOR.ljust(4096, b"\0")
  os.write(fd, event(11, create))


  def send(channel, command, data):
      report = channel + bytes([command]) + struct.pack(">H", len(data))
      report = (report + data).ljust(64, b"\0")
      os.write(fd, event(12, struct.pack("<H", 64) + report))


  while True:
      received = os.read(fd, EVENT)
      if struct.unpack_from("<I", received)[0] != 6:
          continue
      size = struct.unpack_from("<H", received, 4 + 4096)[0]
      data = received[4:4 + size]
      if len(data) == 65:
          data = data[1:]
      channel, command = data[0:4], data[4]
      length = struct.unpack(">H", data[5:7])[0]
      payload = data[7:7 + length]
      if command == 0x86:
          # CTAPHID 2, version 1.0.0, CBOR and no CTAP1 messages.
          send(channel, 0x86, payload[:8] + CHANNEL + b"\x02\x01\x00\x00\x0c")
      elif command == 0x90 and payload[:1] == b"\x04":
          send(channel, 0x90, b"\x00" + INFO)
      else:
          # ERR_INVALID_CMD
          send(channel, 0xbf, b"\x01")
''
