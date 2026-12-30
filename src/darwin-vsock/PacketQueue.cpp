#include "PacketQueue.h"

// Every packet is one descriptor, so descriptor N always has buffer N.
bool PacketQueue::open(IOVirtIOTransport *device, uint16_t index)
{
    fDevice = device;
    if (!device->initQueue(&fQueue, index, kPackets))
        return false;
    device->enableFreeList(&fQueue);
    for (uint16_t slot = 0; slot < fQueue.queueSize; slot++) {
        fBuffers[slot] = IOBufferMemoryDescriptor::inTaskWithPhysicalMask(kernel_task,
            kIODirectionInOut | kIOMemoryPhysicallyContiguous, kPacketBytes, 0xFFFFF000ULL);
        if (!fBuffers[slot])
            return false;
        bzero(fBuffers[slot]->getBytesNoCopy(), kPacketBytes);
    }
    return true;
}

void PacketQueue::close()
{
    for (IOBufferMemoryDescriptor *&buffer : fBuffers)
        OSSafeReleaseNULL(buffer);
    if (fDevice)
        fDevice->freeQueue(&fQueue);
}

PacketHeader *PacketQueue::packet(uint16_t slot)
{
    return static_cast<PacketHeader *>(fBuffers[slot]->getBytesNoCopy());
}

// Hands over the buffer of the descriptor that is free next.
void PacketQueue::post(uint32_t length, bool write)
{
    VirtIOChainEntry entry = {
        fBuffers[fQueue.freeHead]->getPhysicalAddress(), length, write, false,
    };
    fDevice->addDescChainFree(&fQueue, &entry, 1);
}

void PacketQueue::offerAll()
{
    while (fQueue.numFree > 0)
        post(kPacketBytes, true);
}

PacketHeader *PacketQueue::take(uint16_t *slot)
{
    uint32_t length = 0;
    while (fDevice->pollForCompletion(&fQueue, 0, &length, slot)) {
        if (*slot >= fQueue.queueSize)
            continue;
        PacketHeader *header = packet(*slot);
        // The device says how much it wrote. A header that claims more is wrong.
        if (length >= sizeof(*header) && length <= kPacketBytes &&
            header->length <= length - sizeof(*header))
            return header;
        offer(*slot);
    }
    return NULL;
}

void PacketQueue::offer(uint16_t slot)
{
    fDevice->freeDescChain(&fQueue, slot);
    post(kPacketBytes, true);
}

PacketHeader *PacketQueue::claim()
{
    uint16_t sent = 0;
    while (fDevice->pollForCompletion(&fQueue, 0, NULL, &sent))
        if (sent < fQueue.queueSize)
            fDevice->freeDescChain(&fQueue, sent);
    return fQueue.numFree > 0 ? packet(fQueue.freeHead) : NULL;
}

void PacketQueue::send(const PacketHeader *packet)
{
    post(static_cast<uint32_t>(sizeof(*packet)) + packet->length, false);
    notify();
}

bool PacketQueue::interruptWith(uint16_t vector)
{
    return fDevice->setMsixVectors(&fQueue, vector, IOVirtIOTransport::kNoVector);
}
