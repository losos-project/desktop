/* The window drawn with Direct3D 12. */

struct frames {
   ID3D12Device *device;
   ID3D12CommandQueue *queue;
   ID3D12CommandAllocator *memory;
   ID3D12GraphicsCommandList *list;
   ID3D12Fence *fence;
   HANDLE drawn;
   IDXGISwapChain3 *chain;
   ID3D12Resource *pictures[2];
   D3D12_CPU_DESCRIPTOR_HANDLE views[2];
};

static void
direct3d12_open(HWND window, struct frames *f)
{
   IDXGIFactory4 *factory;
   IDXGIAdapter *adapter;
   must(window, "DXGI",
        CreateDXGIFactory1(&IID_IDXGIFactory4, (void **)&factory));
   must(window, "the adapter",
        IDXGIFactory4_EnumAdapters(factory, 0, &adapter));
   must(window, "the device",
        D3D12CreateDevice((IUnknown *)adapter, D3D_FEATURE_LEVEL_11_0,
                          &IID_ID3D12Device, (void **)&f->device));
   name_adapter(window, "Direct3D 12", adapter);

   const D3D12_COMMAND_QUEUE_DESC direct = { 0 };
   must(window, "the queue",
        ID3D12Device_CreateCommandQueue(f->device, &direct,
                                        &IID_ID3D12CommandQueue,
                                        (void **)&f->queue));
   const DXGI_SWAP_CHAIN_DESC1 wanted = {
      .Width = WIDTH,
      .Height = HEIGHT,
      .Format = DXGI_FORMAT_R8G8B8A8_UNORM,
      .SampleDesc = { 1, 0 },
      .BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT,
      .BufferCount = 2,
      .SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD,
   };
   IDXGISwapChain1 *chain;
   must(window, "the swap chain",
        IDXGIFactory4_CreateSwapChainForHwnd(factory, (IUnknown *)f->queue,
                                             window, &wanted, NULL, NULL,
                                             &chain));
   IDXGISwapChain1_QueryInterface(chain, &IID_IDXGISwapChain3,
                                  (void **)&f->chain);
}

static void
direct3d12_prepare(HWND window, struct frames *f)
{
   const D3D12_DESCRIPTOR_HEAP_DESC two = {
      .Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
      .NumDescriptors = 2,
   };
   ID3D12DescriptorHeap *heap;
   must(window, "the views",
        ID3D12Device_CreateDescriptorHeap(
           f->device, &two, &IID_ID3D12DescriptorHeap, (void **)&heap));
   const D3D12_CPU_DESCRIPTOR_HANDLE first =
      ID3D12DescriptorHeap_GetCPUDescriptorHandleForHeapStart(heap);
   const UINT step = ID3D12Device_GetDescriptorHandleIncrementSize(
      f->device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
   for (int i = 0; i < 2; i++) {
      f->views[i].ptr = first.ptr + i * step;
      IDXGISwapChain3_GetBuffer(f->chain, i, &IID_ID3D12Resource,
                                (void **)&f->pictures[i]);
      ID3D12Device_CreateRenderTargetView(f->device, f->pictures[i], NULL,
                                          f->views[i]);
   }

   ID3D12Device_CreateCommandAllocator(
      f->device, D3D12_COMMAND_LIST_TYPE_DIRECT, &IID_ID3D12CommandAllocator,
      (void **)&f->memory);
   must(window, "the commands",
        ID3D12Device_CreateCommandList(
           f->device, 0, D3D12_COMMAND_LIST_TYPE_DIRECT, f->memory, NULL,
           &IID_ID3D12GraphicsCommandList, (void **)&f->list));
   ID3D12GraphicsCommandList_Close(f->list);
   ID3D12Device_CreateFence(f->device, 0, D3D12_FENCE_FLAG_NONE,
                            &IID_ID3D12Fence, (void **)&f->fence);
   f->drawn = CreateEventA(NULL, FALSE, FALSE, NULL);
}

static void
direct3d12_turn(struct frames *f, UINT i, D3D12_RESOURCE_STATES from,
                D3D12_RESOURCE_STATES to)
{
   const D3D12_RESOURCE_BARRIER barrier = {
      .Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
      .Transition = { f->pictures[i], 0, from, to },
   };
   ID3D12GraphicsCommandList_ResourceBarrier(f->list, 1, &barrier);
}

static void
direct3d12(HWND window)
{
   struct frames f;
   direct3d12_open(window, &f);
   direct3d12_prepare(window, &f);

   for (unsigned frame = 0; goes_on(); frame++) {
      const UINT i = IDXGISwapChain3_GetCurrentBackBufferIndex(f.chain);
      ID3D12CommandAllocator_Reset(f.memory);
      ID3D12GraphicsCommandList_Reset(f.list, f.memory, NULL);
      direct3d12_turn(&f, i, D3D12_RESOURCE_STATE_PRESENT,
                      D3D12_RESOURCE_STATE_RENDER_TARGET);
      ID3D12GraphicsCommandList_ClearRenderTargetView(
         f.list, f.views[i], background, 0, NULL);
      for (int n = 0; n < SQUARES; n++) {
         float colour[4];
         const RECT place = square(frame, n, colour);
         ID3D12GraphicsCommandList_ClearRenderTargetView(
            f.list, f.views[i], colour, 1, &place);
      }
      direct3d12_turn(&f, i, D3D12_RESOURCE_STATE_RENDER_TARGET,
                      D3D12_RESOURCE_STATE_PRESENT);
      ID3D12GraphicsCommandList_Close(f.list);
      ID3D12CommandQueue_ExecuteCommandLists(
         f.queue, 1, (ID3D12CommandList **)&f.list);
      must(window, "a frame", IDXGISwapChain3_Present(f.chain, 1, 0));
      ID3D12CommandQueue_Signal(f.queue, f.fence, frame + 1);
      ID3D12Fence_SetEventOnCompletion(f.fence, frame + 1, f.drawn);
      WaitForSingleObject(f.drawn, INFINITE);
      must_be_blue(window);
   }
}
