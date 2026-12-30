// Packets on their way between the kernel's sockets and the device.
#include "LososVsock.h"

#include <IOKit/IOLib.h>

extern "C" {
#include <sys/errno.h>
#include <sys/kpi_mbuf.h>
}

errno_t LososVsock::cid(void *provider, uint32_t *cid)
{
    *cid = static_cast<LososVsock *>(provider)->fCid;
    return 0;
}

errno_t LososVsock::socketChanged(void *)
{
    return 0;
}

// The kernel holds the socket's lock here, so packets of one socket keep their
// order. `data` is this function's to free.
errno_t LososVsock::putMessage(void *provider, struct vsock_address source,
    struct vsock_address target, enum vsock_operation operation, uint32_t bufferSize,
    uint32_t forwarded, mbuf_t data)
{
    PacketHeader header = {};
    header.sourceCid = source.cid;
    header.targetCid = target.cid;
    header.sourcePort = source.port;
    header.targetPort = target.port;
    header.type = kPacketStream;
    header.bufferSize = bufferSize;
    header.forwarded = forwarded;

    errno_t error = Packet::encode(operation, &header)
        ? static_cast<LososVsock *>(provider)->sendPackets(header, data)
        : ENOTSUP;
    if (data)
        mbuf_freem_list(data);
    return error;
}

errno_t LososVsock::sendPackets(PacketHeader header, mbuf_t data)
{
    size_t left = data ? mbuf_pkthdr_len(data) : 0, offset = 0;
    errno_t error = 0;

    IOLockLock(fSendLock);
    do {
        PacketHeader *packet = claimPacket();
        if (!packet) {
            error = ENOBUFS;
            break;
        }
        header.length = static_cast<uint32_t>(IOMin(left, size_t(PacketQueue::kDataBytes)));
        *packet = header;
        if (header.length > 0)
            error = mbuf_copydata(data, offset, header.length, packet + 1);
        if (error)
            break;
        fSend.send(packet);
        offset += header.length;
        left -= header.length;
    } while (left > 0);
    IOLockUnlock(fSendLock);
    return error;
}

// Called with the send lock held, which it lets go of while it waits.
PacketHeader *LososVsock::claimPacket()
{
    PacketHeader *packet = fSend.claim();
    for (unsigned waited = 0; !packet && waited < kSendWaitMs; waited++) {
        IOLockUnlock(fSendLock);
        IOSleep(1);
        IOLockLock(fSendLock);
        packet = fSend.claim();
    }
    return packet;
}

void LososVsock::packetsArrived(IOInterruptEventSource *, int)
{
    uint16_t slot = 0;
    bool any = false;
    while (const PacketHeader *packet = fReceive.take(&slot)) {
        deliver(packet);
        fReceive.offer(slot);
        any = true;
    }
    if (any)
        fReceive.notify();
}

// A packet for a socket that is gone is answered by the kernel with a reset.
void LososVsock::deliver(const PacketHeader *packet)
{
    enum vsock_operation operation;
    if (packet->type != kPacketStream || packet->targetCid != fCid ||
        !Packet::decode(packet, &operation))
        return;

    mbuf_t data = NULL;
    if (operation == VSOCK_PAYLOAD) {
        if (packet->length == 0 ||
            mbuf_allocpacket(MBUF_WAITOK, packet->length, NULL, &data) != 0)
            return;
        if (mbuf_copyback(data, 0, packet->length, packet + 1, MBUF_WAITOK) != 0) {
            mbuf_freem(data);
            return;
        }
    }
    struct vsock_address source = { static_cast<uint32_t>(packet->sourceCid), packet->sourcePort };
    struct vsock_address target = { fCid, packet->targetPort };
    vsock_put_message(source, target, operation, packet->bufferSize, packet->forwarded, data,
        VSOCK_PROTO_STANDARD);
}
