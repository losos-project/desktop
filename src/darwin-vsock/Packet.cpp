#include "Packet.h"

bool Packet::encode(enum vsock_operation operation, PacketHeader *header)
{
    header->flags = 0;
    switch (operation) {
    case VSOCK_REQUEST:
        header->operation = kPacketRequest;
        return true;
    case VSOCK_RESPONSE:
        header->operation = kPacketResponse;
        return true;
    case VSOCK_PAYLOAD:
        header->operation = kPacketData;
        return true;
    case VSOCK_SHUTDOWN:
        header->operation = kPacketShutdown;
        header->flags = kShutdownBoth;
        return true;
    case VSOCK_SHUTDOWN_RECEIVE:
        header->operation = kPacketShutdown;
        header->flags = kShutdownReceive;
        return true;
    case VSOCK_SHUTDOWN_SEND:
        header->operation = kPacketShutdown;
        header->flags = kShutdownSend;
        return true;
    case VSOCK_RESET:
        header->operation = kPacketReset;
        return true;
    case VSOCK_CREDIT_UPDATE:
        header->operation = kPacketCreditUpdate;
        return true;
    case VSOCK_CREDIT_REQUEST:
        header->operation = kPacketCreditRequest;
        return true;
    }
    return false;
}

bool Packet::decode(const PacketHeader *header, enum vsock_operation *operation)
{
    switch (header->operation) {
    case kPacketRequest:
        *operation = VSOCK_REQUEST;
        return true;
    case kPacketResponse:
        *operation = VSOCK_RESPONSE;
        return true;
    case kPacketReset:
        *operation = VSOCK_RESET;
        return true;
    case kPacketData:
        *operation = VSOCK_PAYLOAD;
        return true;
    case kPacketCreditUpdate:
        *operation = VSOCK_CREDIT_UPDATE;
        return true;
    case kPacketCreditRequest:
        *operation = VSOCK_CREDIT_REQUEST;
        return true;
    case kPacketShutdown:
        switch (header->flags & kShutdownBoth) {
        case kShutdownReceive:
            *operation = VSOCK_SHUTDOWN_RECEIVE;
            return true;
        case kShutdownSend:
            *operation = VSOCK_SHUTDOWN_SEND;
            return true;
        case kShutdownBoth:
            *operation = VSOCK_SHUTDOWN;
            return true;
        }
        return false;
    }
    return false;
}
