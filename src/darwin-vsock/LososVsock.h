// Sockets between PureDarwin and the computer it runs on: gives the kernel's
// AF_VSOCK the virtio socket device of the virtual machine.
#pragma once

#include <IOKit/IOInterruptEventSource.h>
#include <IOKit/IOService.h>
#include <IOKit/IOWorkLoop.h>
#include <IOKit/pci/IOPCIDevice.h>

#include "PacketQueue.h"

class LososVsock : public IOService {
    OSDeclareDefaultStructors(LososVsock);

public:
    bool start(IOService *provider) override;
    void stop(IOService *provider) override;
    void free() override;

private:
    enum Queue : uint16_t { kReceiveQueue = 0, kSendQueue = 1 };
    // How long a full queue may take to drain before a packet is given up.
    enum { kSendWaitMs = 10000 };

    // What the kernel's sockets call. `provider` is the driver.
    static errno_t cid(void *provider, uint32_t *cid);
    static errno_t socketChanged(void *provider);
    static errno_t putMessage(void *provider, struct vsock_address source,
        struct vsock_address target, enum vsock_operation operation,
        uint32_t bufferSize, uint32_t forwarded, mbuf_t data);

    bool openDevice();
    bool openInterrupt();
    bool openSockets();
    PacketHeader *claimPacket();
    errno_t sendPackets(PacketHeader header, mbuf_t data);
    void packetsArrived(IOInterruptEventSource *source, int count);
    void deliver(const PacketHeader *packet);

    IOPCIDevice *fDevice;
    IOVirtIOTransport fTransport;
    PacketQueue fReceive;
    PacketQueue fSend;
    IOLock *fSendLock;
    IOWorkLoop *fWorkLoop;
    IOInterruptEventSource *fInterrupt;
    struct vsock_transport fSockets;
    uint32_t fCid;
};
