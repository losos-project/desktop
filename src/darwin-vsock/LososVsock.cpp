#include "LososVsock.h"

#include <IOKit/IOLib.h>

#define super IOService
OSDefineMetaClassAndStructors(LososVsock, IOService);

bool LososVsock::start(IOService *provider)
{
    if (!super::start(provider))
        return false;
    fDevice = OSDynamicCast(IOPCIDevice, provider);
    if (!fDevice || !fDevice->open(this)) {
        fDevice = NULL;
        return false;
    }
    fDevice->retain();
    if (!openDevice() || !openInterrupt() || !openSockets()) {
        IOLog("LososVsock: the socket device didn't start\n");
        stop(provider);
        return false;
    }
    IOLog("LososVsock: this machine is %u\n", fCid);
    registerService();
    return true;
}

bool LososVsock::openDevice()
{
    // Interrupts are messages. The shared interrupt line stays quiet.
    fDevice->configWrite16(kIOPCIConfigCommand,
        fDevice->configRead16(kIOPCIConfigCommand) | kIOPCICommandInterruptDisable);
    fSendLock = IOLockAlloc();
    if (!fSendLock || !fTransport.attach(fDevice) || !fTransport.negotiateFeatures(0) ||
        !fTransport.deviceConfig())
        return false;
    fCid = *reinterpret_cast<volatile uint32_t *>(fTransport.deviceConfig());
    return fReceive.open(&fTransport, kReceiveQueue) && fSend.open(&fTransport, kSendQueue);
}

bool LososVsock::openInterrupt()
{
    int type = 0, source = 1;
    while (fDevice->getInterruptType(source, &type) == kIOReturnSuccess &&
        !(type & kIOInterruptTypePCIMessaged))
        source++;
    if (!(type & kIOInterruptTypePCIMessaged))
        return false;

    fWorkLoop = IOWorkLoop::workLoop();
    fInterrupt = IOInterruptEventSource::interruptEventSource(this,
        OSMemberFunctionCast(IOInterruptEventAction, this, &LososVsock::packetsArrived),
        fDevice, source);
    if (!fWorkLoop || !fInterrupt || fWorkLoop->addEventSource(fInterrupt) != kIOReturnSuccess)
        return false;
    // The device takes its vectors only once messages are on, and QEMU reads
    // them when the driver says it is ready.
    fInterrupt->enable();
    return fReceive.interruptWith(static_cast<uint16_t>(source - 1)) &&
        fSend.interruptWith(IOVirtIOTransport::kNoVector);
}

bool LososVsock::openSockets()
{
    fReceive.offerAll();
    fTransport.setDriverOk();
    fReceive.notify();
    fSockets = {
        .protocol = VSOCK_PROTO_STANDARD,
        .provider = this,
        .get_cid = &LososVsock::cid,
        .attach_socket = &LososVsock::socketChanged,
        .detach_socket = &LososVsock::socketChanged,
        .put_message = &LososVsock::putMessage,
    };
    if (vsock_add_transport(&fSockets) != 0) {
        fSockets.provider = NULL;
        return false;
    }
    return true;
}

void LososVsock::stop(IOService *provider)
{
    if (fSockets.provider) {
        vsock_remove_transport(&fSockets);
        vsock_reset_transport(&fSockets);
        fSockets.provider = NULL;
    }
    if (fInterrupt && fWorkLoop) {
        fInterrupt->disable();
        fWorkLoop->removeEventSource(fInterrupt);
    }
    fTransport.detach();
    if (fDevice)
        fDevice->close(this);
    super::stop(provider);
}

void LososVsock::free()
{
    fReceive.close();
    fSend.close();
    OSSafeReleaseNULL(fInterrupt);
    OSSafeReleaseNULL(fWorkLoop);
    OSSafeReleaseNULL(fDevice);
    if (fSendLock)
        IOLockFree(fSendLock);
    super::free();
}
