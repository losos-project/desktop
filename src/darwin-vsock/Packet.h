// What a virtio socket device reads and writes (VIRTIO 1.2, section 5.10.6).
#pragma once

#include <stdint.h>

extern "C" {
#include <sys/kernel_types.h>
#include <sys/vsock_transport.h>
}

// The header in front of every packet, little endian as this processor is.
struct PacketHeader {
    uint64_t sourceCid;
    uint64_t targetCid;
    uint32_t sourcePort;
    uint32_t targetPort;
    uint32_t length;
    uint16_t type;
    uint16_t operation;
    uint32_t flags;
    uint32_t bufferSize;
    uint32_t forwarded;
} __attribute__((packed));

static_assert(sizeof(PacketHeader) == 44, "the header is 44 bytes");

enum PacketType : uint16_t { kPacketStream = 1 };

enum PacketOperation : uint16_t {
    kPacketRequest = 1,
    kPacketResponse = 2,
    kPacketReset = 3,
    kPacketShutdown = 4,
    kPacketData = 5,
    kPacketCreditUpdate = 6,
    kPacketCreditRequest = 7,
};

enum PacketShutdown : uint32_t {
    kShutdownReceive = 1,
    kShutdownSend = 2,
    kShutdownBoth = 3,
};

// The names the kernel's sockets have for the same operations.
struct Packet {
    // Writes `operation` into `header`. False for one the device has no name for.
    static bool encode(enum vsock_operation operation, PacketHeader *header);

    // Reads the operation out of `header`. False for one sockets don't know.
    static bool decode(const PacketHeader *header, enum vsock_operation *operation);
};
