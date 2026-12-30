// One of the device's queues, with a buffer behind every descriptor.
#pragma once

#include "IOVirtIOTransport.h"
#include "Packet.h"

class PacketQueue {
public:
    enum { kPackets = 64, kPacketBytes = 16384, kDataBytes = kPacketBytes - sizeof(PacketHeader) };

    // Sets up queue `index` of the device. Close it whether or not this works.
    bool open(IOVirtIOTransport *device, uint16_t index);
    void close();

    // Gives the device every free buffer to write packets into.
    void offerAll();

    // The next packet that arrived, or NULL. Its buffer goes back with `offer`.
    PacketHeader *take(uint16_t *slot);
    void offer(uint16_t slot);

    // A free buffer to fill with a packet, or NULL while the device has them all.
    PacketHeader *claim();
    // Sends the packet written into the buffer that `claim` returned.
    void send(const PacketHeader *packet);

    void notify() { fDevice->notify(&fQueue); }
    bool interruptWith(uint16_t vector);

private:
    PacketHeader *packet(uint16_t slot);
    void post(uint32_t length, bool write);

    IOVirtIOTransport *fDevice;
    VirtQueue fQueue;
    IOBufferMemoryDescriptor *fBuffers[kPackets];
};
