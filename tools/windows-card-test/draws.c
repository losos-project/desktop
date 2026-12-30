/* A window that is drawn with Direct3D 11, Direct3D 12 or OpenGL, whichever
 * this program's own name has in it, as an app of the Start menu has no
 * arguments. What draws it is in the window's title, where
 * tools/ci-windows-install reads it.
 */
#define COBJMACROS
#define INITGUID
#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#define WIDL_C_INLINE_WRAPPERS
#include <windows.h>
#include <GL/gl.h>
#include <d3d11_1.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include <stdio.h>

enum { WIDTH = 640, HEIGHT = 480, SQUARES = 6 };

static const float background[4] = { .1f, .2f, .4f, 1 };

/* A square and its colour in a frame: they move, so frames differ. */
static RECT
square(unsigned frame, int i, float colour[4])
{
   const int x = 40 + i * 95, y = 120 + (frame * 3 + i * 40) % 200;
   colour[0] = i / 5.f;
   colour[1] = 1 - i / 5.f;
   colour[2] = frame % 100 / 100.f;
   colour[3] = 1;
   return (RECT){ x, y, x + 80, y + 80 };
}

/* False once the window is closed. */
static BOOL
goes_on(void)
{
   MSG message;
   while (PeekMessageA(&message, NULL, 0, 0, PM_REMOVE)) {
      if (message.message == WM_QUIT)
         return FALSE;
      DispatchMessageA(&message);
   }
   return TRUE;
}

static LRESULT CALLBACK
on_message(HWND window, UINT message, WPARAM w, LPARAM l)
{
   if (message == WM_DESTROY)
      PostQuitMessage(0);
   return DefWindowProcA(window, message, w, l);
}

static void
name(HWND window, const char *api, const char *card)
{
   char title[256];
   snprintf(title, sizeof(title), "%s on %s", api, card);
   SetWindowTextA(window, title);
}

static void
name_adapter(HWND window, const char *api, IDXGIAdapter *adapter)
{
   DXGI_ADAPTER_DESC about;
   char card[128];
   IDXGIAdapter_GetDesc(adapter, &about);
   WideCharToMultiByte(CP_UTF8, 0, about.Description, -1, card,
                       sizeof(card), NULL, NULL);
   name(window, api, card);
}

/* Shows the step that failed, and ends. */
static void
must(HWND window, const char *step, HRESULT result)
{
   char why[64];
   if (SUCCEEDED(result))
      return;
   snprintf(why, sizeof(why), "nothing, %s failed: %lx", step, result);
   name(window, "Drawn", why);
   while (goes_on())
      WaitMessage();
   ExitProcess(1);
}

/* The background is blue. Where a driver swaps red and blue it is brown. */
static void
must_be_blue(HWND window)
{
   HDC surface = GetDC(window);
   const COLORREF seen = GetPixel(surface, 4, 4);
   ReleaseDC(window, surface);
   must(window, "blue",
        seen != CLR_INVALID && GetRValue(seen) > GetBValue(seen) ? E_FAIL
                                                                 : S_OK);
}

#include "direct3d11.h"
#include "direct3d12.h"
#include "opengl.h"

int WINAPI
WinMain(HINSTANCE program, HINSTANCE none, LPSTR line, int shown)
{
   (void)none, (void)line, (void)shown;
   char path[MAX_PATH];
   GetModuleFileNameA(NULL, path, sizeof(path));

   const WNDCLASSA kind = {
      .style = CS_OWNDC,
      .lpfnWndProc = on_message,
      .hInstance = program,
      .hCursor = LoadCursorA(NULL, IDC_ARROW),
      .lpszClassName = "draws",
   };
   RegisterClassA(&kind);
   RECT size = { 0, 0, WIDTH, HEIGHT };
   const DWORD style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
   AdjustWindowRect(&size, style, FALSE);
   HWND window = CreateWindowA("draws", "Draws", style, 100, 100,
                               size.right - size.left,
                               size.bottom - size.top, NULL, NULL, program,
                               NULL);

   if (strstr(path, "direct3d11"))
      direct3d11(window);
   else if (strstr(path, "direct3d12"))
      direct3d12(window);
   else
      opengl(window);
   return 0;
}
