/* The window drawn with Direct3D 11. */

static void
direct3d11(HWND window)
{
   const DXGI_SWAP_CHAIN_DESC wanted = {
      .BufferDesc = { WIDTH, HEIGHT, { 0 }, DXGI_FORMAT_R8G8B8A8_UNORM },
      .SampleDesc = { 1, 0 },
      .BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT,
      .BufferCount = 2,
      .OutputWindow = window,
      .Windowed = TRUE,
      .SwapEffect = DXGI_SWAP_EFFECT_DISCARD,
   };
   IDXGISwapChain *frames;
   ID3D11Device *device;
   ID3D11DeviceContext *context;
   must(window, "the device",
        D3D11CreateDeviceAndSwapChain(
           NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0,
           D3D11_SDK_VERSION, &wanted, &frames, &device, NULL, &context));

   IDXGIDevice *shown;
   IDXGIAdapter *adapter;
   ID3D11Device_QueryInterface(device, &IID_IDXGIDevice, (void **)&shown);
   IDXGIDevice_GetAdapter(shown, &adapter);
   name_adapter(window, "Direct3D 11", adapter);

   ID3D11Texture2D *picture;
   ID3D11RenderTargetView *view;
   ID3D11DeviceContext1 *context1;
   must(window, "the picture",
        IDXGISwapChain_GetBuffer(frames, 0, &IID_ID3D11Texture2D,
                                 (void **)&picture));
   must(window, "the view",
        ID3D11Device_CreateRenderTargetView(
           device, (ID3D11Resource *)picture, NULL, &view));
   must(window, "the context",
        ID3D11DeviceContext_QueryInterface(
           context, &IID_ID3D11DeviceContext1, (void **)&context1));

   for (unsigned frame = 0; goes_on(); frame++) {
      ID3D11DeviceContext1_ClearRenderTargetView(context1, view, background);
      for (int i = 0; i < SQUARES; i++) {
         float colour[4];
         const RECT place = square(frame, i, colour);
         ID3D11DeviceContext1_ClearView(context1, (ID3D11View *)view, colour,
                                        &place, 1);
      }
      must(window, "a frame", IDXGISwapChain_Present(frames, 1, 0));
      must_be_blue(window);
   }
}
